"""Step 6: inventory at every timepoint after t0: `audit` (stale only), then save `status`.

Usage: uv run --no-project python -I experiments/demo1-research-aging/inventory.py <underpin binary> data/demo1/archive data/demo1/ledger data/demo1
"""
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import history  # noqa: E402
from record_facts import underpin  # noqa: E402


def main(binary, archive, ledger, target):
    for t in history.timepoints()[1:]:
        env = {**os.environ, "UNDERPIN_NOW": t, "UNDERPIN_ARCHIVE": str(pathlib.Path(archive).resolve()), "UNDERPIN_AUTHOR": "demo1-inventory"}
        a = underpin(binary, ledger, env, "audit")
        s = underpin(binary, ledger, env, "status")
        pathlib.Path(target, f"audit_{t[:10]}.json").write_text(json.dumps(a, ensure_ascii=False))
        pathlib.Path(target, f"status_{t[:10]}.json").write_text(json.dumps(s, ensure_ascii=False))
        colors = {}
        for x in s:
            colors[x["color"]] = colors.get(x["color"], 0) + 1
        print(t[:10], "checked", a["checked"], colors)


if __name__ == "__main__":
    main(*sys.argv[1:])
