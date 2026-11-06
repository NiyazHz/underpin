"""Step 7: ground truth and metrics K1–K5 (see experiments/demo1-research-aging/PREREGISTRATION.md).

Independent of underpin: facts come from the history (facts.py), truth from the predicates written by agent B.
From underpin only the markings after `audit` are read (status_<date>.json from inventory.py).

Usage: uv run --no-project python -I experiments/demo1-research-aging/truth.py data/demo1/cache experiments/demo1-research-aging/repos.json data/demo1 \
        experiments/demo1-research-aging/conclusions.json experiments/demo1-research-aging/predicates.py [count] > experiments/demo1-research-aging/replay_results.md
"""
import json
import math
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import facts as F  # noqa: E402
import history  # noqa: E402

# Agent B wrote its predicates against the German fact names of the original run (kept verbatim, see experiments/demo1-research-aging/README.md).
ALIAS = {"sterne": "stars", "lizenz": "license", "archiviert": "archived"}


def typed(w):
    """underpin value (canonical JSON, date or bucket) → Python value for the predicates."""
    out = {}
    for k, v in w.items():
        out[k] = json.loads(v) if k in ("release", "license", "archived") else v
    return out


class Facts:
    """Access f(repo, fact) for predicates; remembers what was read (for K4)."""

    def __init__(self, table, now):
        self.table, self.now, self.read = table, now[:10], set()
        self.jetzt = self.now  # attribute name used by the recorded (German) predicates

    def __call__(self, repo, fact):
        fact = ALIAS.get(fact, fact)
        self.read.add((repo, fact))
        return self.table.get(repo, {}).get(fact)


def days(a, b):
    """Days from date a to date b (YYYY-MM-DD)."""
    import datetime as dt
    return (dt.date.fromisoformat(b[:10]) - dt.date.fromisoformat(a[:10])).days


def load_predicates(file):
    """The predicates come from agent B and were committed and read before t0. Executed with restricted builtins."""
    ns = {"__builtins__": {"len": len, "max": max, "min": min, "sorted": sorted, "any": any, "all": all, "sum": sum,
                           "int": int, "str": str, "float": float, "abs": abs, "set": set, "list": list, "True": True, "False": False, "None": None},
          "days": days, "tage": days}
    exec(compile(pathlib.Path(file).read_text(), str(file), "exec"), ns)
    return ns["PREDICATES"] if "PREDICATES" in ns else ns["PRAEDIKATE"]  # the recorded run used PRAEDIKATE


FAULTY = {}


def evaluate(pred, fid, fx):
    """Evaluate a predicate; an error ⇒ the conclusion is excluded and reported (not silently counted as false)."""
    try:
        return bool(pred[fid](fx))
    except Exception as e:  # noqa: BLE001
        FAULTY.setdefault(fid, f"{type(e).__name__}: {e}")
        return None


def wilson(k, n, z=1.96):
    if n == 0:
        return (float("nan"), float("nan"))
    p = k / n
    d = 1 + z * z / n
    m = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return (m - h, m + h)


def main(cache, repos_file, data, concl_file, pred_file, count=None):
    data = pathlib.Path(data)
    repos = [r["repo"] for r in json.loads(pathlib.Path(repos_file).read_text())["repos"][: int(count or F.K["count"])]]
    raw = {r: F.raw_data(r, cache) for r in repos}
    tp = history.timepoints()
    t0 = tp[0]

    def table(t):
        tab, unc = {}, {}
        for r in repos:
            resp, u = F.responses(raw[r], t)
            tab[r], unc[r] = typed(F.values(resp)), u
        return tab, unc

    tab0, uncertain = table(t0)
    base = json.loads((data / "facts_t0.json").read_text())  # #n → {repo, fact, value}
    concl = json.loads(pathlib.Path(concl_file).read_text())  # [{id, nr, text, on or auf}] (nr added after recording)
    pred = load_predicates(pred_file)

    # transitive base facts per conclusion according to A's premises
    def base_of(f, visited=()):
        s = set()
        for a in f.get("on", f.get("auf", [])):
            if a in base:
                s.add((base[a]["repo"], base[a]["fact"]))
            else:
                target = next((g for g in concl if g["id"] == a or g["nr"] == a), None)
                if target and target["id"] not in visited:
                    s |= base_of(target, visited + (f["id"],))
        return s

    read, true0 = {}, {}
    for f in concl:
        fx = Facts(tab0, t0)
        true0[f["id"]] = evaluate(pred, f["id"], fx)
        read[f["id"]] = set(fx.read)

    print("# Demo 1 replay: result tables\n")
    print(f"t0 = {t0}, {len(repos)} repos, {len(base)} base facts, {len(concl)} conclusions\n")
    print(f"Conclusions true at t0 according to their predicate: {sum(1 for v in true0.values() if v)} of {len(concl)} (false ones are not counted as 'flipped')\n")

    # K4 (time-independent, read sets united over all timepoints)
    results = {}
    for t in tp[1:]:
        tab, _ = table(t)
        changed = {(r, k) for r in repos for k in F.SCHEMA if tab0[r].get(k) != tab[r].get(k) and k not in uncertain[r]}
        status = {s["nr"]: s for s in json.loads((data / f"status_{t[:10]}.json").read_text())}
        audit = json.loads((data / f"audit_{t[:10]}.json").read_text())
        rows = []
        for f in concl:
            fx = Facts(tab, t)
            w = evaluate(pred, f["id"], fx)
            read[f["id"]] |= fx.read
            unscored = f["id"] in FAULTY or any(k in uncertain.get(r, ()) for r, k in read[f["id"]])
            rows.append({"id": f["id"], "true0": true0[f["id"]], "true": w, "unscored": unscored,
                         "v2": status[f["nr"]]["color"] in ("amber", "red"),
                         "v1c": any(r in f["text"] or r.split("/")[1] in f["text"] for r, _ in changed)})
        results[t] = (rows, changed, audit, tab)

    complete = {f["id"]: read[f["id"]] <= base_of(f) for f in concl}
    primary = {f["id"]: sorted(read[f["id"]])[0][0] if read[f["id"]] else "?" for f in concl}

    print("## K1 Share of changed base facts (against t0, reconstructible only)\n")
    print("| Timepoint | " + " | ".join(F.SCHEMA) + " | release+commit |")
    print("|---|" + "---|" * (len(F.SCHEMA) + 1))
    for t, (_, changed, _, _) in results.items():
        cells = []
        for k in F.SCHEMA:
            n = sum(1 for r in repos if k not in uncertain[r] and tab0[r].get(k) is not None)
            cells.append(f"{sum(1 for g in changed if g[1] == k)}/{n}" if n else "–")
        rc = sum(1 for g in changed if g[1] in ("release", "commit"))
        nrc = sum(1 for r in repos for k in ("release", "commit") if k not in uncertain[r] and tab0[r].get(k) is not None)
        print(f"| {t[:10]} | " + " | ".join(cells) + f" | {100 * rc / max(nrc, 1):.0f} % |")

    print("\n## K2/K3 Cascade against the comparison methods\n")
    print("Scored: conclusions that are true at t0 and only read reconstructible facts. Flipped: true at t0, false at t.\n")
    print("| Timepoint | scored | flipped | K2 all (Wilson) | K2 complete | false alarms V2 | V1 | V1b | V1c recall | V1c false alarms | audit checks |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t, (rows, changed, audit, _) in results.items():
        g = [z for z in rows if z["true0"] and not z["unscored"]]
        flip = [z for z in g if not z["true"]]
        tp_ = sum(z["v2"] for z in flip)
        kv = [z for z in flip if complete[z["id"]]]
        lo, hi = wilson(tp_, len(flip))
        fa_v2 = sum(z["v2"] and z["true"] for z in g)
        days_since = dict(zip(tp, F.K["timepoints_days"]))[t]
        fa_v1 = sum(z["true"] for z in g) if days_since >= 14 else 0
        fa_v1b = sum(z["true"] for z in g) if changed else 0
        v1c_tp = sum(z["v1c"] for z in flip)
        fa_v1c = sum(z["v1c"] and z["true"] for z in g)
        k2 = f"{tp_}/{len(flip)} [{lo:.2f}–{hi:.2f}]" if flip else "–"
        k2v = f"{sum(z['v2'] for z in kv)}/{len(kv)}" if kv else "–"
        print(f"| {t[:10]} | {len(g)} | {len(flip)} | {k2} | {k2v} | {fa_v2} | {fa_v1} | {fa_v1b} | {v1c_tp}/{len(flip)} | {fa_v1c} | {audit.get('checked')} |")

    main_t = tp[F.K["timepoints_days"].index(F.K["main_timepoint_days"])]
    rows = [z for z in results[main_t][0] if z["true0"] and not z["unscored"]]
    flip = [z for z in rows if not z["true"]]
    if flip:
        rng, vals = random.Random(1), []
        cl = sorted({primary[z["id"]] for z in rows})
        for _ in range(2000):
            draw = [rng.choice(cl) for _ in cl]
            k = [z for c in draw for z in flip if primary[z["id"]] == c]
            if k:
                vals.append(sum(z["v2"] for z in k) / len(k))
        vals.sort()
        print(f"\nK2 (all) at the main timepoint {main_t[:10]}: cluster bootstrap over repos, 95 % CI [{vals[int(.025 * len(vals))]:.2f}–{vals[int(.975 * len(vals)) - 1]:.2f}]")
    print(f"\n## K4 Completeness of the premises\n\n{sum(complete.values())} of {len(concl)} conclusions ({100 * sum(complete.values()) / max(len(concl), 1):.0f} %) name all facts their predicate reads.\n")
    incomplete = [f["id"] for f in concl if not complete[f["id"]]]
    if incomplete:
        print("Incomplete: " + ", ".join(incomplete) + "\n")
    if FAULTY:
        print("## Excluded because of an error in the predicate\n\n" + "\n".join(f"- {k}: {v}" for k, v in FAULTY.items()) + "\n")
    print(f"## K5 Checking effort\n\nRe-collection: {len({F.url(k, r) for r in repos for k in F.SCHEMA})} URLs per timepoint; audit see column above.")


if __name__ == "__main__":
    main(*sys.argv[1:])
