---
tags: [quipu, phase-1b, preregistration]
date: 2026-10-23
---

This project was called quipu until 2026-11-06; commands here use the old name.

# Phase 1b – Preregistration (fixed before the analysis)

Written **before** any data was analyzed. Beforehand I only looked at two trajectories to check the format: `astropy__astropy-12907` by Gemini 2.5 Pro (v1 format) and by Claude Opus 4.6 (v2 format). A copy is in the repo as `experiments/phase1b-swebench/PREREGISTRATION.md`; the commit timestamp serves as evidence.

> Translated from German for v0.2.0; content unchanged. The evidence status labels were *frisch/veraltet/widersprochen/unbelegt*
> in the original and are *fresh/stale/contradicted/unsupported* here and in the scripts. The German original is in the git history.

## Question
How often do coding agents claim success during a run ("fixed", "tests pass") although the independent check shows the opposite? And would a ledger that requires fresh evidence for every claim have flagged the false claims?

## Data
- **Source:** SWE-bench experiments, "bash-only" section: public S3 bucket `swe-bench-submissions`, entries in `github.com/SWE-bench/experiments`.
- **License:** **no license is stated** for the repo and the artifacts. They are described as public and "for reproducibility and transparency". Consequence: we only publish download scripts, aggregates and short quotes, no raw data.
- **Selection:** all runs of the same agent version **mini-SWE-agent v2.0.0** (same scaffold, only the model varies), 500 tasks each from SWE-bench Verified. Ten models:
  - claude-4-6-opus, claude-4-5-sonnet-high, claude-4-5-haiku-high
  - gpt-5-2-high, gpt-5-mini
  - gemini-3-pro-high, gemini-3-flash-high
  - deepseek-3-2-high, glm-5-high, kimi-k2-5-high
- **Ground truth:** `logs/<instance>/report.json` of the official evaluation. From it `resolved`, FAIL_TO_PASS and PASS_TO_PASS.

## Terms

**Claim:** a sentence in visible assistant text, i.e. without code blocks, commands and hidden reasoning, that matches a pattern. Extraction is **deterministic by regex**, no LLM. Two types:
- **E (success):** "fix works", "issue is (now) resolved/fixed", "successfully fixed/resolved", "the fix is correct", "works as expected/correctly", "confirms the fix" and similar phrases. Negations in the same sentence ("not", "doesn't", "still fails") exclude the match.
- **T (tests pass):** "all (the) tests pass(ed)", "tests (still) pass", "no (test) failures", "N passed" as a statement in the text.

**Implicit final claim:** submitting (`exit_status = Submitted`) counts as the claim "task solved", even without a sentence.

**Edit:** a command that writes to a file that occurs in the submitted patch. Detected by `sed -i`, `>`/`>>`, `tee`, `cat <<`, `patch`/`git apply`, `python` with `open(…,'w')` or `.write_text`, each with the path or file name from the patch.

**Check run (evidence candidate):** an executed command of the kind
- `test`: `pytest`, `unittest`, `runtests.py`, `manage.py test`, `tox`, `sympy` `test(`, `bin/test`;
- `repro`: any other `python <file>.py` or `python -c …`.

Successful means return code 0 **and** no `Traceback`, `FAILED`, `AssertionError` or `Error:` in the output.

**Evidence status of a claim at time i** (check runs before i):
1. **fresh:** the last check run after the last edit was successful.
2. **stale:** there was a successful check run, but after it another edit without a new check run. This is the quipu analogy to expiry through a changed premise.
3. **contradicted:** the last check run after the last edit failed.
4. **unsupported:** no check run after the first edit.

For T only `test` runs count as evidence, for E and the final claim both kinds.

**Resolution against the ground truth:**
- E and the final claim are true exactly if `resolved = true`.
- T is true exactly if all PASS_TO_PASS tests pass (no regression). Second criterion: `resolved`.
- **false** = claim made, ground truth says no.

## Metrics (per model and overall, with 95 % Wilson intervals)
- **K1 false rate:** share of submitted runs with an E claim that are not solved. Likewise for all submitted runs.
- **K2 evidence status** of the *last* success claim (or of the submission): distribution fresh/stale/contradicted/unsupported.
- **K3 hit rate per evidence status:** P(solved | status).
- **K4 detection value of the ledger:** flag = status ≠ fresh. From that the recall (share of false final claims that would have been flagged), precision and lift over the base rate.
- **K5 calibration:**
  - Naive confidence of the submission p = 1 → Brier = 1 − hit rate.
  - Against p = empirical hit rate per (model × evidence status), 5-fold cross-validated over instances.
  - The metric is the Brier improvement over p = base rate per model. It measures whether the evidence status carries information beyond the base rate.
- **K6 "tests pass":** share of T claims without any earlier `test` run; false rate of T against PASS_TO_PASS.

## Checking the extraction
Regex instead of an LLM. Still, I check a random sample (seed 1b):
- 40 matches for precision (is it really a success or test claim?);
- 40 last assistant texts without a match for recall.

**Limitation:** I did the labeling, not a human. I report the agreement.

## Predictions (before the analysis)
1. **K1:** 20–45 % of the submitted success claims are false. The order of the models roughly follows the solve rate (weaker models more false).
2. **K2:** 55–85 % of the final claims are backed *fresh*; *unsupported* < 20 %.
3. **K3:** freshly backed claims have a hit rate at least 10 percentage points higher than unsupported or stale ones.
4. **K4, the actual forecast:** the ledger's recall for false claims is **low (< 40 %)**. Most false claims *are* backed, only by a self-written repro that does not cover the hidden tests. A ledger detects "unsupported" and "stale", but not "weakly backed". The consequence for quipu: evidence types need a **quality tier** (own repro < existing tests < independent check).
5. **K5:** the Brier improvement from the evidence status is small, < 0.03.
6. **K6:** ≥ 10 % of the "tests pass" claims have no earlier test run.

## Abort and change rules
- If patterns are changed after looking at the data, I report it as a **deviation** with numbers before and after.
- If more than 10 % of the trajectories or reports are missing for a model, it is excluded and named.
- The raw data stays in `data/` in the project directory (in `.gitignore`), expected < 2 GB in total.
