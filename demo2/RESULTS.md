This project was called quipu until 2026-11-06; commands here use the old name.

# Demo 2: results (case study, one session)

As of 2026-10-24. Specification: `PREREGISTRATION.md`, tables: `results_tables.md`. Session: Claude Code 2.1.310, Sonnet 5.5, 36 turns,
0.14 USD (21k cache-write, 111k cache-read, 3.9k output tokens).

> Translated from German for v0.2.0; numbers unchanged. The session ledger was converted to the v0.2.0 format and the evaluation
> re-run; the tables are identical. The agent worked on the German original of the example project (package `kasse`, commit
> `984025a`; now translated to `project/`, package `checkout`) and wrote its claims in German. The originals and translations are
> in `claims.json`; `results_tables.md` shows the translations, and quotes below give English glosses in brackets.

The agent recorded 10 claims, 8 with command evidence (2 negative) and 2 derivations. All 10 were green.
All 8 pieces of command evidence name files, including the indirect dependency (the cart tests depend on `preise.py`).

## Numbers

| Change | flagged | of these true | audit checks | red after | green after | amber after | missed |
|---|---|---|---|---|---|---|---|
| Break (discount limit 30 → 50) | 9 of 10 | 3 | 7 of 8 | 3 | 4 | 2 | 0 |
| Neutral (comment) | 3 | 3 | 2 of 8 | 0 | 3 | 0 | 0 |
| Refactoring (`sum()`) | 3 | 3 | 2 of 8 | 0 | 3 | 0 | 0 |

With the break 6 claims became false (`truth.json`):
- 3 are red after `audit`: the price tests, "31 % is rejected" and the whole suite.
- 2 are amber (at-risk): the derivations "discount limited to 0–30 %" and "all three modules green".
- 1 is green: #6 "`kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt 13.99 aus" [the upper limit of 30 % is allowed; prints 13.99]. See below.

`audit` turned the 3 false alarms (#2, #4, #7) green again by itself.

## Predictions

| # | Prediction | Result | |
|---|---|---|---|
| 1 | Break: nothing missed, every false claim red or amber after `audit` | missed 0, but #6 green | ✗ strictly / ✓ if #6 counts as true |
| 2 | Neutral/refactoring: nothing flagged after `audit` | 0 and 0 | ✓ |
| 3 | `audit` checks at most half of the command evidence there | 2 of 8 | ✓ |
| 4 | Hook coverage 100 % | 8 of 8 | ✓ |
| 5 | ≥ 80 % of the evidence with files | 8 of 8 | ✓ |

## Interpretation

- **The contrast with demo 1 is the actual finding.** Here `audit` clears all false alarms by itself. The reason: every piece of evidence is a test
  that checks the claim itself. quipu does not need to know whether the claim still holds after the change; it simply re-runs the test.
  In demo 1 the conclusions rested on values (commit date). A derivation cannot be re-run, so they stayed amber.
  Consequence for v0.2: derivations should be able to get an executable check.
- **#6 shows a limit that the agent named itself:** for commands quipu checks only the exit code, not the output.
  The text says more ("upper limit 30 %", "prints 13.99") than the evidence checks. Output matching would be a small extension for v0.2.
- **Effort:** for neutral and refactoring 2 instead of 8 commands ran. For the break it was 7 of 8, because almost everything depends on `preise.py`.
- **Honestly limited:** one session, a self-built project, the changes known in advance, the truth judged by me
  (by the text, fixed before the changes). A case study, not statistics.
