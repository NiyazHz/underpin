# Phase 1c – Preregistration (2026-10-23)

> Translated from German for v0.2.0; content unchanged. File references are the current English names
> (`experiments/phase1b-swebench/exploratory_quality.md` was `explorativ_guete.md`). The German original is in the git history.

Question: does the **independence** of the last evidence before the submission predict whether the submission is right –
beyond the model's strength (solve rate) and the difficulty of the task?

Data: the same 10 × 500 runs as phase 1b (mini-SWE-agent v2.0.0, SWE-bench Verified),
submitted runs with a report only. Truth: `resolved` from `report.json`.

## Prior knowledge (disclosed)

From phase 1b I know the exploratory quality-tier analysis (`experiments/phase1b-swebench/exploratory_quality.md`):
"relevant tests green" 74.6 % solved, "no green run" 66.3 %, within the task +1.5 / −3.5 pp.
Those tiers used the hidden FAIL_TO_PASS test names. Phase 1c uses **only what a tool
sees at run time** (commands, outputs, changed files). The predictions below are made in the light of this prior knowledge.

## Operationalization

Reused from `experiments/phase1b-swebench/analyze.py`: `events`, `cmd_kind` (edit / run `test` / run `repro`),
`patch_files`; green = return code 0 and no `Traceback|FAILED|AssertionError|Error:` in the output.
Considered are **green runs after the last edit**. The tier of the submission is the **highest** tier
among these runs (the best a ledger could show at the time of submission).

- **Own files** of the agent: files written during the run by redirect/`tee`/`cat <<`
  (`REDIR_TARGET_RE`), files under `/tmp`, and files newly created in the submitted diff (`new file mode`).
- **Targets** of a run: all tokens in the command that end in `.py` or contain a path/module name with
  `test` (after removing the tool names `pytest`, `runtests.py`, `unittest`).

Tiers:

- **S0 no evidence:** no green run after the last edit.
- **S1 own evidence:** a green run whose targets are all own files, or a `repro` run
  (`python -c`, `python - <<`, `python script.py`), or a test run whose targets are all own files.
- **S2 foreign evidence:** a green `test` run with at least one target that is not an own file,
  or without an explicit target (whole suite). Existing test files that the agent only modified count
  as foreign here (sensitivity below).
- **S3 foreign evidence, relevant:** as S2, and a foreign target matches a changed source file:
  a token from the stem or the parent directory names of a changed non-test file (length > 3, not
  `__init__`, `test`, `tests`, not the top package level such as `django`) occurs in the target.

Auxiliary quantities:
- **Difficulty** of the task for model m: share of the **other 9** models that solve it
  (leave-one-model-out), in three classes: 0–3, 4–6, 7–9 of 9.
- **Sensitivity A:** targets that are existing test files modified by the agent (in the diff, not new)
  count as own.

## Metrics

- **M1** share and error rate (1 − solved) per tier, overall and per model, Wilson 95 % CI.
- **M2 (main measure of the effect)** error rate difference **S1 − (S2∪S3)**, Mantel-Haenszel weighted over
  strata model × difficulty class. 95 % CI by cluster bootstrap over tasks (1,000 draws).
  In addition raw (unstratified) and stratified by model only.
- **M3** the same for S0 − (S2∪S3) and S2 − S3.
- **M4 (main measure of prediction)** Brier, 5-fold CV over tasks, computed per model and pooled:
  (a) p = solve rate of the model (baseline, ≈ 0.20), (b) p = rate per model × tier,
  (c) p = rate per model × difficulty, (d) (c) plus an additive tier offset (mean residual
  per tier in the training part). Gains b−a and d−c with bootstrap CI (paired errors, over tasks).
- **M5** effect per model: number of models in which S1 has a higher error rate than S2∪S3
  (stratified by difficulty).
- **Checking the assignment:** ≥ 40 random submissions, stratified by tier (10 each for S0–S3, seed 1),
  checked by me (an agent, not a human) against the commands after the last edit. Precision per tier.

## Criteria

- **Clear:** M2 ≥ 5 pp with a CI lower bound > 0 **and** M4 gain d−c ≥ 0.005 with a CI lower bound > 0.
- **Weak:** M2 CI lower bound > 0, but one of the two measures below the threshold.
- **Null finding:** M2 CI contains 0 or |M2| < 2 pp, and gain d−c < 0.002.
- No abort planned; fewer than 100 submissions in S1 or S2∪S3 are reported as a shortcoming.

## Predictions

1. Raw, S1 has an error rate at least **5 pp** higher than S2∪S3.
2. After stratification (model × difficulty) the difference shrinks to **< 3 pp**; result "weak" or "null finding", not "clear".
3. Brier gain of the tier beyond model strength (b−a) **< 0.005**; beyond model strength + difficulty (d−c) **< 0.003**.
4. S2 − S3 (relevant vs. not) adjusted **< 3 pp**.
5. S1 is the most frequent tier in at least **3** models; S0 covers **≤ 10 %** of the submissions overall.
6. Difficulty explains more than the tier: the Brier gain c−a is **at least 10 times** as large as b−a.
