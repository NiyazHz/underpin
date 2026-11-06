This project was called quipu until 2026-11-06; commands here use the old name.

# Demo 1 replay: results

As of 2026-10-24. Preregistered in `docs/dev/SPEC-v0.1.md` §5 and `experiments/demo1-research-aging/PREREGISTRATION.md`. Tables: `replay_results.md`.
80 repos, 381 base facts, 120 conclusions (agent A: Sonnet 5.5), truth via predicates (agent B: Opus 5.5).
All 120 conclusions are true at t0 according to their predicate. **Scored: 82.** 38 read a fact that cannot be reconstructed in the replay
(stars, archived, 5 licenses, 2 releases) and are not scored.

> Translated from German for v0.2.0; numbers unchanged. The tables were regenerated with the v0.2.0 binary and are identical
> (see the note at the end of `PREREGISTRATION.md`).

## Scoring at the main timepoint (t0 + 56 days = 2026-09-25): **partial success**

| Level (in order) | Condition | Value | |
|---|---|---|---|
| 1 not evaluable | < 10 flipped | 20 flipped | no |
| 2 failure | Wilson lower bound K2 < 0.70 or K2 < 0.85 | K2 = 20/20 = 1.00 [0.84–1.00] | no |
| 3 **partial success** | K2 ≥ 0.85, but false alarms V2 > 0.5 × V1b | 40 > 0.5 × 62 = 31 | **yes** |

## Predictions (8 weeks)

| # | Prediction | Result | |
|---|---|---|---|
| 1 | K1 release+commit ≥ 25 % | 87 % | ✓ |
| 2 | K2 all ≥ 0.85, complete ≥ 0.95 | 1.00 / 1.00 | ✓ |
| 3 | 30–80 % of the V2 flags are false alarms | 40 of 60 = 67 % | ✓ |
| 4 | false alarms V2 ≤ 0.5 × V1b | 40 / 62 = 0.65 | ✗ |
| 5 | K4 between 70 % and 95 % | 98 % (118/120) | ✗ (higher) |
| 6 | V1c recall < 0.7 | 0.95 (19/20) | ✗ |

Over the four timepoints (2/4/8/12 weeks): flipped 14/15/20/18, K2 1.00 each time, false alarms V2 37/42/40/43, V1b 68/67/62/64.

## Interpretation

- **False alarms:** 31 of the 40 are "X is (not) actively maintained". The commit date changed, but the conclusion still
  holds. quipu only sees that the premise changed, not whether the conclusion survives. That is the price
  of the cascade, and here it is higher than predicted.
- **V1 = V1b** at every timepoint: after 14 days all TTLs have expired, and almost every repo has some changed fact.
  Both comparison methods therefore flag everything. V2 saves 22 of 62 false alarms (35 %) compared with "re-check everything".
- **V1c** is strong because A writes the full repo name into every text and something changes in 92 % of the repos. But it also
  flags almost everything (53 false alarms). Prediction 6 was wrong.
- **K2 = 1.00** is partly built into the replay: `audit` sees exactly the reconstructed responses (K0 = 1),
  and the premises are 98 % complete. What is measured is mainly that graph and expiry (`until:`) reach every flip.
  The cluster bootstrap is degenerate [1.00–1.00] because no flip is missed.
- **K4 98 %:** incomplete are F66 and F111 (aggregates over lists of repos). 70–95 % were predicted. A names its premises
  more completely than expected, probably because it works without tools from a fixed list of facts.
- **Truth = a model.** B's readings apply unchanged, e.g. F01 ("Stichtag 2026-07-31", cut-off date): every later commit makes it false.
- **Checking effort (K5):** `audit` makes 223 checks per timepoint, 381 after 8 weeks, because then the 30-day TTLs are stale too.
  A re-collection needs 240 URLs. The reason for the difference: per repo three facts hang on the same URL `/repos/o/r`,
  and every fact is checked on its own. So `audit` hardly saves fetches here; when everything is stale, it even makes more.

## Usage

M3 client test 0.06 USD, agent A 0.33 USD (42k tokens without cache reads), agent B 0.39 USD (25k). Together 0.78 USD.
