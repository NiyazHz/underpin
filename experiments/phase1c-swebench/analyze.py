"""Phase 1c: independence of the last evidence before the submission (see PREREGISTRATION.md).

Usage: uv run --no-project python -I experiments/phase1c-swebench/analyze.py data/swebench data/out > experiments/phase1c-swebench/results_tables.md
Also writes data/out/tiers.csv and data/out/tier_sample.txt (sample for manual checking).
"""
import csv
import json
import pathlib
import random
import re
import sys
from collections import Counter, defaultdict

sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "phase1b-swebench"))
import analyze as a  # noqa: E402

COUNT = Counter()
TIERS = ["S0", "S1", "S2", "S3"]
TOOL_TOKENS = ("pytest", "runtests.py", "unittest", "bin/test")
SKIP_TOKENS = {"__init__", "test", "tests"}
TOKEN_SPLIT = re.compile(r"[\s;&|()'\"`=,]+")
# Deviation from PREREGISTRATION.md: TEST_RE from 1b also matches mere mentions (pip install pytest, cat tox.ini,
# src/_pytest/..., from unittest import ...). A test run here means: a command segment starts with a test runner.
SEGMENT_SPLIT = re.compile(r"&&|\|\||;|\||\n")
PREFIX_RE = re.compile(r"^\s*(?:(?:export\s+)?\w+=\S*\s+|timeout\s+\d+\s+|env\s+)*")
RUNNER_RE = re.compile(
    r"^(?:(?:python[0-9.]*|coverage\s+run)\s+(?:-\w+\s+)*-m\s+(?:pytest|unittest|django\s+test)\b"
    r"|py\.?test\b|(?:python[0-9.]*\s+)?(?:\S*/)?runtests\.py\b(?!.*--help)|(?:\S*/)?bin/test\b|tox\b"
    r"|(?:python[0-9.]*\s+)?(?:\S*/)?manage\.py\s+test\b)")


def runner_segments(cmd):
    return [seg for seg in (PREFIX_RE.sub("", x) for x in SEGMENT_SPLIT.split(cmd)) if RUNNER_RE.match(seg)]


def norm(p):
    p = p.strip()
    for pre in ("/testbed/", "./"):
        if p.startswith(pre):
            p = p[len(pre):]
    return p


def new_files(diff):
    return set(re.findall(r"^diff --git a/(\S+) b/\S+\nnew file mode", diff or "", flags=re.M))


TESTFILE_RE = re.compile(r"(^|/)(tests?|testing)(/|$)|(^|/)(unit)?test_|_tests?\.py$")


def targets(cmd):
    out = []
    if "runtests.py" in cmd:  # Django labels such as sessions_tests or queries (deviation, after the sample check)
        after = cmd.split("runtests.py", 1)[1]
        out += [t for t in TOKEN_SPLIT.split(after) if t and not t.startswith("-") and re.fullmatch(r"[A-Za-z_][\w.]*", t)]
    for t in TOKEN_SPLIT.split(cmd):
        if not t or t.startswith("-") or any(t.endswith(x) for x in TOOL_TOKENS):
            continue
        t = norm(t)
        path = t.split("::")[0]
        if path.endswith(".py") or ("test" in t and ("/" in t or "." in t or "::" in t)):
            out.append(path)
    return out


def relevance_tokens(files):
    toks = set()
    for f in files:
        if TESTFILE_RE.search(f):  # formerly "test" in f: excluded all src/_pytest/ files
            continue
        parts = pathlib.PurePath(f).parts
        for t in [pathlib.PurePath(f).stem, *parts[1:-1]]:
            if len(t) > 3 and t not in SKIP_TOKENS:
                toks.add(t)
    return toks


def is_own(path, own):
    return path.startswith("/tmp") or path in own or pathlib.PurePath(path).name in {pathlib.PurePath(o).name for o in own}


def classify_run(cmd, run, own, rel):
    if run == "repro":
        return "S1"
    tg = [t for seg in runner_segments(cmd) for t in targets(seg)]
    foreign = [t for t in tg if not is_own(t, own)]
    if tg and not foreign:
        return "S1"
    if any(r in t for t in foreign for r in rel):
        return "S3"
    return "S2"


def tier_of(d):
    diff = d.get("info", {}).get("submission", "")
    files = a.patch_files(diff)
    created = new_files(diff)
    modified_tests = {f for f in files if "test" in f.lower() and f not in created}
    rel = relevance_tokens(files)
    own_written, last_edit, green, tail = set(created), -1, [], []
    for pos, ev in enumerate(a.events(d.get("messages", []))):
        if ev[0] != "cmd":
            continue
        cmd = ev[1]
        is_edit, run = a.cmd_kind(cmd, files, strict=False)  # 1c corrects this itself, see below
        for t in a.REDIR_TARGET_RE.findall(a.NOISE_REDIR.sub(" ", cmd)):
            own_written.add(norm(t))  # scripts written in the same command are own scripts too
        if is_edit:
            last_edit, green, tail = pos, [], []
            continue  # an edit command is not a check run
        if run == "test" and not runner_segments(cmd):
            COUNT["test_without_runner"] += 1
            run = "repro" if a.REPRO_RE.search(cmd) and not a.BUILD_RE.search(cmd) else None
        if run and ev[2] == 0 and not a.FAIL_OUT_RE.search(ev[3] or ""):
            green.append((cmd, run, set(own_written)))
        tail.append((cmd, ev[2]))
    if not green:
        return "S0", "S0", [("rc=%s" % rc, None, c) for c, rc in tail[-3:]], files
    rank = TIERS.index
    labelled = [(classify_run(c, r, ow, rel), classify_run(c, r, ow | modified_tests, rel), c) for c, r, ow in green]
    return (max((x[0] for x in labelled), key=rank), max((x[1] for x in labelled), key=rank), labelled, files)


def collect(src, out):
    rows, details = [], {}
    for run_dir in sorted(p for p in src.iterdir() if p.is_dir()):
        model = run_dir.name.split("_mini-v2.0.0_")[-1]
        for tp in sorted((run_dir / "trajs").glob("*/*.traj.json")):
            d = json.loads(tp.read_text())
            iid = d.get("instance_id") or tp.parent.name
            rp = run_dir / "logs" / iid / "report.json"
            if not rp.exists() or d.get("info", {}).get("exit_status") != "Submitted":
                continue
            rep = json.loads(rp.read_text())
            rep = rep.get(iid, rep) if "resolved" not in rep else rep
            t, ts, lab, files = tier_of(d)
            rows.append({"model": model, "instance": iid, "tier": t, "tier_sensA": ts,
                         "resolved": bool(rep.get("resolved"))})
            details[(model, iid)] = (lab, files)
    with open(out / "tiers.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)
    return rows, details


def write_sample(rows, details, out, k=10, seed=3):
    rng = random.Random(seed)
    with open(out / "tier_sample.txt", "w") as f:
        for t in TIERS:
            for r in rng.sample([r for r in rows if r["tier"] == t], k):
                lab, files = details[(r["model"], r["instance"])]
                f.write(f"=== {t} {r['model']} {r['instance']} changed={files}\n")
                for lt, _, c in [x for x in lab if x[0] in (t, None) or x[0].startswith("rc=")][:2]:
                    f.write(f"  [{lt}] {c[:160]!r}\n")


def add_difficulty(rows, all_runs):
    solved = defaultdict(set)
    for r in all_runs:
        if r["resolved"] == "True":
            solved[r["instance"]].add(r["model"])
    for r in rows:
        k = len(solved[r["instance"]] - {r["model"]})
        r["diff"] = "0-3" if k <= 3 else ("4-6" if k <= 6 else "7-9")


def grp(t):
    return {"S1": "X", "S2": "Y", "S3": "Y"}.get(t)


def mh_rd(rows, strat, gx, gy, weights=None):
    """Mantel-Haenszel difference of the error rate gx − gy over strata strat(r)."""
    c = defaultdict(lambda: [0.0, 0.0, 0.0, 0.0])  # n_x, err_x, n_y, err_y
    for i, r in enumerate(rows):
        w = weights[i] if weights else 1
        if not w:
            continue
        g = 0 if gx(r) else (2 if gy(r) else None)
        if g is None:
            continue
        c[strat(r)][g] += w
        c[strat(r)][g + 1] += w * (not r["resolved"])
    num = den = 0.0
    for nx, ex, ny, ey in c.values():
        if nx and ny:
            wk = nx * ny / (nx + ny)
            num += wk * (ex / nx - ey / ny)
            den += wk
    return num / den if den else float("nan")


def boot_weights(rows, reps=1000, seed=7):
    rng = random.Random(seed)
    insts = sorted({r["instance"] for r in rows})
    for _ in range(reps):
        cnt = defaultdict(int)
        for i in rng.choices(insts, k=len(insts)):
            cnt[i] += 1
        yield [cnt[r["instance"]] for r in rows]


def ci(vals):
    v = sorted(x for x in vals if x == x)
    return v[int(0.025 * len(v))], v[int(0.975 * len(v)) - 1]


def brier_parts(rows, folds=5, seed=1):
    """Out-of-fold squared errors per row for the variants a–d."""
    insts = sorted({r["instance"] for r in rows})
    random.Random(seed).shuffle(insts)
    fold = {i: n % folds for n, i in enumerate(insts)}
    err = {k: [0.0] * len(rows) for k in "abcd"}
    for f in range(folds):
        tr = [r for r in rows if fold[r["instance"]] != f]

        def rate(key):
            s = defaultdict(lambda: [0, 0])
            for r in tr:
                s[key(r)][0] += r["resolved"]
                s[key(r)][1] += 1
            return {k: v[0] / v[1] for k, v in s.items()}

        pm = rate(lambda r: r["model"])
        pmt = rate(lambda r: (r["model"], r["tier"]))
        pmd = rate(lambda r: (r["model"], r["diff"]))
        res = defaultdict(list)
        for r in tr:
            res[r["tier"]].append(r["resolved"] - pmd[(r["model"], r["diff"])])
        off = {t: sum(v) / len(v) for t, v in res.items()}
        for i, r in enumerate(rows):
            if fold[r["instance"]] != f:
                continue
            y = r["resolved"]
            p = {"a": pm[r["model"]],
                 "b": pmt.get((r["model"], r["tier"]), pm[r["model"]]),
                 "c": pmd.get((r["model"], r["diff"]), pm[r["model"]])}
            p["d"] = min(1.0, max(0.0, p["c"] + off.get(r["tier"], 0.0)))
            for k in "abcd":
                err[k][i] = (y - p[k]) ** 2
    return err


def main(src, out):
    src, out = pathlib.Path(src), pathlib.Path(out)
    rows, details = collect(src, out)
    write_sample(rows, details, out)
    add_difficulty(rows, list(csv.DictReader(open(out / "runs.csv"))))
    models = sorted({r["model"] for r in rows})

    print("## M1 Share and error rate per tier\n")
    print("| Model | n | " + " | ".join(f"{t}: share / error rate" for t in TIERS) + " |")
    print("|---|---|" + "---|" * len(TIERS))
    for m in models + ["ALL"]:
        rs = [r for r in rows if m in ("ALL", r["model"])]
        cells = []
        for t in TIERS:
            k = [r for r in rs if r["tier"] == t]
            cells.append(f"{100*len(k)/len(rs):.0f} % / {a.fmt(sum(not r['resolved'] for r in k), len(k))}")
        print(f"| {m} | {len(rs)} | " + " | ".join(cells) + " |")
    print(f"\nCommands detected as tests without a real test runner (reclassified): {COUNT['test_without_runner']}")
    print("\nSensitivity A (modified existing test files = own), overall:\n")
    for t in TIERS:
        k = [r for r in rows if r["tier_sensA"] == t]
        print(f"- {t}: {len(k)} submissions, error rate {a.fmt(sum(not r['resolved'] for r in k), len(k))}")

    print("\n## M2/M3 Differences of the error rate (pp), 95 % CI, cluster bootstrap over tasks\n")
    print("| Comparison | raw | stratified by model | stratified by model × difficulty |")
    print("|---|---|---|---|")
    comps = [("S1 − (S2∪S3)", lambda r: r["tier"] == "S1", lambda r: r["tier"] in ("S2", "S3"), "tier"),
             ("S0 − (S2∪S3)", lambda r: r["tier"] == "S0", lambda r: r["tier"] in ("S2", "S3"), "tier"),
             ("S2 − S3", lambda r: r["tier"] == "S2", lambda r: r["tier"] == "S3", "tier"),
             ("Sens. A: S1 − (S2∪S3)", lambda r: r["tier_sensA"] == "S1", lambda r: r["tier_sensA"] in ("S2", "S3"), "a")]
    strata = [lambda r: 0, lambda r: r["model"], lambda r: (r["model"], r["diff"])]
    bws = list(boot_weights(rows))
    for name, gx, gy, _ in comps:
        cells = []
        for s in strata:
            est = mh_rd(rows, s, gx, gy)
            lo, hi = ci([mh_rd(rows, s, gx, gy, w) for w in bws])
            cells.append(f"{100*est:+.1f} [{100*lo:+.1f}; {100*hi:+.1f}]")
        print(f"| {name} | " + " | ".join(cells) + " |")

    print("\n## M5 S1 − (S2∪S3) per model, stratified by difficulty (pp)\n")
    print("| Model | n S1 | n S2∪S3 | difference |")
    print("|---|---|---|---|")
    pos = 0
    for m in models:
        rs = [r for r in rows if r["model"] == m]
        est = mh_rd(rs, lambda r: r["diff"], comps[0][1], comps[0][2])
        pos += est > 0
        print(f"| {m} | {sum(r['tier']=='S1' for r in rs)} | {sum(r['tier'] in ('S2','S3') for r in rs)} | {100*est:+.1f} |")
    print(f"\nModels with a positive difference: {pos} of {len(models)}")

    print("\n## M4 Brier (5-fold CV over tasks)\n")
    err = brier_parts(rows)
    n = len(rows)
    mean = {k: sum(v) / n for k, v in err.items()}
    print("| Variant | Brier |")
    print("|---|---|")
    for k, lab in zip("abcd", ["(a) model", "(b) model × tier", "(c) model × difficulty", "(d) (c) + tier offset"]):
        print(f"| {lab} | {mean[k]:.4f} |")
    print("\n| Gain | value | 95 % CI |")
    print("|---|---|---|")
    for lab, x, y in [("a − b (tier beyond model strength)", "a", "b"), ("c − d (tier beyond model strength + difficulty)", "c", "d"),
                      ("a − c (difficulty beyond model strength)", "a", "c")]:
        diffs = [err[x][i] - err[y][i] for i in range(n)]
        boots = [sum(w[i] * diffs[i] for i in range(n)) / sum(w) for w in bws]
        lo, hi = ci(boots)
        print(f"| {lab} | {sum(diffs)/n:+.4f} | [{lo:+.4f}; {hi:+.4f}] |")
    print("\nBrier per model (a / b / c / d):\n")
    for m in models:
        idx = [i for i, r in enumerate(rows) if r["model"] == m]
        print(f"- {m}: " + " / ".join(f"{sum(err[k][i] for i in idx)/len(idx):.3f}" for k in "abcd"))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
