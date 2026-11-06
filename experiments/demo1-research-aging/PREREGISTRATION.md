This project was called quipu until 2026-11-06; commands here use the old name.

# Demo 1 – Replay specification (preregistered)

As of 2026-10-23. Makes `docs/dev/SPEC-v0.1.md` §5 concrete. This file, `config.json`, `repos.json`, all scripts
in `experiments/demo1-research-aging/`, `conclusions.json` (agent A) and `predicates.py` (agent B) are committed **before** conclusions are recorded
and inventories are computed. Raw data (API responses) stays local in `data/demo1/`.

> Translated from German for v0.2.0. Script and file names are the current English ones (e.g. `facts.py` was `fakten.py`,
> `conclusions.json` was `folgerungen.json`). The recorded agent inputs and outputs (`prompt_a.md`, `prompt_b.md`,
> `conclusions.json`, `predicates.py`, `*.raw.json`) are kept verbatim in German. The German original of this file is in the git history.

## Settings

- **Selection:** GitHub search `topic:mcp-server`, sorted by stars, fetched on 2026-10-23 and frozen in `repos.json`.
  Demo 1 takes the first 40, when extended the first 80.
  Known bias: the selection uses today's state. Repos that have grown strongly since t0 are over-represented.
- **Time:** start S = 2026-10-23, t0 = S − 84 days = **2026-07-31**. Inventories at t0 + 14, 28, **56 (main timepoint)** and 84 days.
- **Base facts** (`facts.py`): five per repo. URL, JSON path, extractor and expiry are in the schema.

  | Fact | Expiry | Replay |
  |---|---|---|
  | release tag | ttl:14d | yes |
  | date of the last commit | ttl:14d | yes |
  | star bucket (bounds 1000/5000/20000) | ttl:14d | no, constant |
  | license | ttl:30d | yes, if the license file is unchanged since t0, otherwise not scored |
  | archived | ttl:30d | no, constant |

  If a fact is missing at t0 (e.g. no release), it is not recorded.
- **Reconstruction** (`facts.responses`):
  - release at t: newest release that is neither a draft nor a pre-release with `published_at ≤ t`, max by `created_at`. Up to 5 pages of 100.
    If they do not reach back to t, the fact counts as not reconstructible for this repo.
  - commit at t: `commits?until=t&per_page=1`.
- **Archive:** responses are cut down to the fields used; otherwise they are unchanged.

## Deviations from the main plan (fixed before t0)

1. **A script records the base facts** (`record_facts.py`), not agent A. quipu does the fetching and extraction anyway.
   A only records conclusions. This saves about 200 tool calls.
2. **Power rule made precise:** expected flips depend on the number of conclusions, not of repos.
   - Formula: expectation = (number of volatile conclusions) × P(volatile fact changes by week 8) × q.
   - q = 0.35 is assumed; P comes from `change_rate.py` over the 40 repos.
   - If the expectation is < 15, **80 repos and 120 conclusions** apply (instead of 40 and 60).
3. **Volatility check before t0** over A's premises (`auf`, transitively). At least half of the conclusions must contain a fact of the kind release, commit or stars.
   Otherwise A gets a second run with a hint about the quota. Both runs are reported.
4. **Agent mode**, open until approval:
   - (a) A records via MCP: realistic and expensive.
   - (b) A delivers JSON, `record_conclusions.py` records it via the CLI: cheap.
   The measured quantities are the same in both.

## Definitions in the evaluation (`truth.py`)

- **Truth:** B's predicate over the fact table at t, reconstructed from the history, without quipu.
  A predicate that fails at run time excludes its conclusion. This is reported.
- **Scored:** the conclusion is true at t0 and only reads reconstructible facts. Conclusions false at t0 are counted but not scored.
- **Flipped:** scored and false at t.
- **V2 flags:** quipu color amber or red after `audit` at t.
- **V1 (TTL):** from t0 + 14 days on, everything is flagged.
- **V1b:** if any base fact has changed since t0, everything is flagged.
- **V1c:** flagged if the text contains the full or short name of a repo with a changed fact.
- **False alarm:** flagged and true at t.
- **K4 complete:** the facts the predicate reads (united over all timepoints) are a subset of the base facts reached transitively via the premises.
- **Cluster bootstrap:** over the first repo read per conclusion (primary repo), 2,000 draws, seed 1.

The scoring levels and predictions from `docs/dev/SPEC-v0.1.md` §5 apply unchanged and are applied to the replay.
K0 is not reported in the replay: archive and truth read the same history, so the value is 1 by construction.

## Order

1. `select_repos.py`
2. `history.py`
3. `change_rate.py` (power decision)
4. `archive.py`
5. `record_facts.py`
6. Agent A (`agent_run.py a`), volatility check, **commit `conclusions.json`**
7. Agent B (`agent_run.py b`, sees only id and text), **commit `predicates.py`**
8. `record_conclusions.py`, `inventory.py`, `truth.py`
9. Results report

## Power decision (2026-10-24, before the t0 records)

`change_rate_40.md`: P(release changes by week 8) = 0.72, P(commit date) = 0.97, mean 0.84.
Expectation with 30 volatile conclusions and q = 0.35: **8.9 < 15** ⇒ according to the rule **80 repos, 120 conclusions**
(`config.json`). The number of chains (conclusions on conclusions) is raised proportionally from 10 to 20.
With 120 conclusions, at least 60 of them volatile, the expectation is 17.8.

Release paging: for n8n and gemini-cli 2 pages reach back before t0. For xerj-org/xerj 5 pages (500 releases)
only reach back to 2026-10-18; there the release fact is not reconstructible according to the rule and is not scored.

## State before agent A (2026-10-24)

- History of 80 repos complete. `change_rate_80.md` for information (P by week 8 ≈ 0.80).
- Archive: 1,200 entries. Base facts at t0: **381 recorded**, 19 not available (mostly repos without a release).
  - xerj-org/xerj and mcp-use/mcp-use: 500 releases do not reach back to t0, release not recorded.
  - Evil0ctal/Douyin_TikTok_Download_API: `commits?until=` returns nothing up to 08-28 although the repo exists since 2021
    (presumably rewritten history); commit fact not recorded.
  - License not scored (license file changed since t0): 5 repos.

## Agent A (2026-10-24)

One run, `claude-sonnet-5-5`, without tools, isolated configuration. Usage: 2 input, 14,295 cache-write,
649 cache-read and 27,666 output tokens (13,938 of them thinking), 0.33 USD.
Result: 120 conclusions, 63 repos touched. Volatility check: **103 of 120** depend transitively on release, commit
or stars (target ≥ 60), so no second run. 32 conclusions rest on conclusions (target ≥ 20), 38 have an expiry `until:` (recorded as `bis:`).
No unknown references, no forward references.

## Agent B (2026-10-24)

One run, `claude-opus-5-5`, without tools, saw only id and text. Usage: 2 input, 10,295 cache-write,
649 cache-read and 15,139 output tokens (4,667 of them thinking), 0.39 USD.
`predicates.py` was read completely before it was run: pure functions over `f`, no imports, no file access, 120 keys.
Notable (taken over unchanged): F01 says "Stichtag 2026-07-31" (cut-off date) in its text; the predicate requires 0 ≤ days(commit, cut-off) ≤ 30. Every commit after the cut-off makes it false (an idiosyncratic but literal reading). Correction: the first version of this note wrongly said F01 could not flip.
Many predicates check the exact value from the text (e.g. the release tag), because A wrote the values into the text.

## Live run dropped (2026-10-24)

Decision of the author: no live run (M7). The replay stays the only result of demo 1, without confirmation and without K0.
Reasons and consequences are in `docs/dev/SPEC-v0.1.md`, section "Deviations during the build".

## Regenerated for v0.2.0 (2026-11-03)

The replay ledger was rebuilt with the English v0.2.0 binary from the cached GitHub responses (no new fetches, no agent run),
using the recorded `conclusions.json` and `predicates.py` unchanged. `replay_results.md` is number-for-number identical to the
original run; `conclusions.json` is byte-identical after recording.
