# Phase 1c – Results: independence of the evidence

As of 2026-10-23. Preregistration: `PREREGISTRATION.md` (committed before the analysis). Tables: `results_tables.md`.
Data: 4,951 submissions, 10 models, SWE-bench Verified, mini-SWE-agent v2.0.0.

> Translated from German for v0.2.0; numbers unchanged. `results_tables.md` was re-generated from the raw data with the
> translated script and is number-for-number identical to the original.

## In short

**Null finding.** How independent the last evidence is says almost nothing about whether the submission is right,
once the model and the task difficulty are known. The big confounder is the **task**, not the evidence.

| Tier | Share | Error rate |
|---|---|---|
| S0 no green run after the last edit | 17 % | 33.7 % |
| S1 own evidence only (own script/repro) | 34 % | 30.2 % |
| S2 foreign project tests, name does not match | 11 % | 30.1 % |
| S3 foreign project tests, name matches the changed file | 38 % | 25.6 % |

Difference of the error rate S1 − (S2∪S3), 95 % CI by cluster bootstrap over tasks:
- raw: **+3.6 pp** [−0.1; +6.9]
- stratified by model: +3.0 [−1.0; +7.1]
- stratified by model × difficulty: **+1.8 pp** [+0.1; +3.7]

S0 − foreign evidence: raw +7.1, adjusted +3.1 [−0.1; +6.2].
Per model (adjusted), S1 is worse in 7 of 10 models. The large values come from
GPT-5.2 (+12) and GPT-5-mini (+9), both with only 51 and 38 pieces of foreign evidence. For the Claude models and
DeepSeek the value lies between −2.4 and +0.4.

Brier score with 5-fold cross-validation:

| Prediction from | Brier |
|---|---|
| (a) model strength | 0.204 |
| (b) model strength + tier | 0.204 (gain −0.0001 [−0.0015; +0.0014]) |
| (c) model strength + difficulty | 0.084 (gain +0.120) |
| (d) model strength + difficulty + tier | 0.084 (gain +0.0001) |

Notable: Claude Opus 4.6 submits without a green run in 16 % of the cases, and exactly there it is most often right
(14 % wrong). Whoever submits without checking apparently does so on easy tasks.

## Criteria and predictions

Criterion: the adjusted difference of +1.8 pp has a CI lower bound above 0, but lies below 2 pp,
and the Brier gain is practically zero. Thus the conditions for "weak" and for "null finding" are
**both** met; the criteria overlap (a flaw of the preregistration). In substance it is a null finding
for prediction, with at most a small effect on average.

| # | Prediction | Result |
|---|---|---|
| 1 | raw S1 ≥ 5 pp worse than S2∪S3 | **wrong** (+3.6) |
| 2 | adjusted < 3 pp, not "clear" | confirmed (+1.8) |
| 3 | Brier gain b−a < 0.005, d−c < 0.003 | confirmed (−0.0001 / +0.0001) |
| 4 | S2 − S3 adjusted < 3 pp | confirmed (+1.2), but the S2/S3 split is unreliable, see below |
| 5 | S1 the most frequent tier in ≥ 3 models **and** S0 ≤ 10 % | **wrong**: the first part held (3 models), but S0 was 17 % |
| 6 | difficulty brings ≥ 10 times more than the tier | confirmed (trivially, because the tier brings ≈ 0) |

## Checking the assignment (labeled by the agent, not by a human)

- **Sample 1** (seed 1, 40 cases): it uncovered errors and was not used for the precision.
- **Sample 2** (seed 2, 40 cases, 10 per tier) after the first correction:
  - axis own/foreign/no evidence: **37 of 40** right (S0 8/10, S1 9/10, S2 10/10, S3 10/10).
  - Errors: twice own evidence was missed (`pip install … && python -c …` and `python -m sphinx` on an own example), once an edit by a Python script with an empty diff was counted as a check.
- **Sample 3** (seed 3, 20 cases S2/S3) after the second correction:
  - S3 is really relevant 10 out of 10 times.
  - But S2 is really not relevant in only 2 of 10 cases. The agents almost always pick topically matching tests (e.g. `aggregation` for `aggregates.py`); only the name does not match.
  - **So S2 versus S3 measures name equality, not relevance.** The main question S1 versus foreign evidence is not affected.

## Deviations from the preregistration

All corrections were made after checking the samples and before the first look at the result tables.

1. **Test run detection replaced.** `TEST_RE` from 1b also matches mere mentions (`pip install pytest`,
   `cat tox.ini`, paths `src/_pytest/…`, `from unittest import mock` in repro scripts). Now only a
   command segment that starts with a test runner counts as a test run. 8,127 commands were reclassified.
   **This also affects phase 1b:** there the sensitivity "only tests as evidence" and K6 ("without an earlier
   test") carry this inaccuracy. I have not recomputed that.
2. Edit commands no longer count as check runs. Scripts written in the same command count as own.
3. Django test labels without a dot (`sessions_tests`) count as targets. Test files are now recognized by path patterns instead of
   `"test" in path`. Before, all pytest-dev source files dropped out because their path contains `_pytest`.
4. There were three samples instead of one (seed 2 for the precision instead of seed 1).
5. The criteria "weak" and "null finding" overlap, see above.

## Limits

- The difficulty comes from the results of the other 9 models (leave-one-model-out). A tool does not have this information
  at run time. It only serves to control the confounder here and is not an available signal.
- Only one agent scaffold and one benchmark are examined. The hidden tests are themselves "foreign tests". Whether an
  independent checker brings more in practice than here remains open: measured is only whether the agent *selected and ran*
  foreign tests *itself*, not a real four-eyes principle.

## Consequence for the v0.1 core

- The quality tier of the evidence is no good as a truth signal. The ledger should record it, but not sell it as a credibility measure.
- What predicts is the **difficulty of the task** (Brier 0.20 → 0.08). A real four-eyes principle
  would need a checker **not chosen by the agent** (e.g. tests that the human or a second agent
  sets). Self-selection of foreign tests is not enough.
- For v0.1 this means: calibration per agent **and per task class**. An estimate of the difficulty at
  run time (e.g. diff size, number of changed files, failures on the way) would be the next measurement before it goes into the core.
