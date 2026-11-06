This project was called quipu until 2026-11-06; commands here use the old name.

# Demo 2 – Specification (preregistered)

As of 2026-10-24. Makes `docs/dev/SPEC-v0.1.md` §5 "Demo 2" concrete. This file, `projekt/`, `prompt.md`, `run.sh`,
`apply_change.py` and `evaluate.py` are committed before the agent session; `truth.json` after the session and before the changes.

> Translated from German for v0.2.0. Script names are the current English ones (`run.sh` was `lauf.sh`, `apply_change.py` was
> `aendern.py`, `evaluate.py` was `auswerten.py`, `truth.json` was `wahrheit.json`). The German original of this file is in the
> git history. The recorded session used the German example project and prompt as preregistered (commit `a8c002e`); this text
> names them as they were. They are now translated: `projekt/` → `project/`, package `kasse` → `checkout`, `preise.py` →
> `prices.py`, `gutschein.py` → `voucher.py`, `warenkorb.py` → `cart.py`, `MAX_RABATT` → `MAX_DISCOUNT`, tests likewise.

## Question

Does quipu help in a coding session, where things change rarely and in a targeted way? Concretely: after a code change, does it flag
the claims that have become false, and how many false alarms does `audit` clear again without human help?

## Setup

- **Project:** `projekt/`, a self-written checkout module (Python, standard library only): prices (tax, discount up to 30 %,
  rounding), cart, voucher codes, command line. 9 tests in 3 files.
- **Session:** one run of Claude Code (isolated configuration `~/.quipu-spike-claude`, hooks and MCP from `run.sh`),
  task in `prompt.md`: record 8–15 claims about the behavior, back them with observations and name the files,
  at least one negative claim, derivations where sensible. The agent changes no code.
  Only reading and the two command forms `uv run --no-project python -m unittest …` and `… -m kasse …` are allowed.
- **Changes** (`apply_change.py`), each on its own copy of project and ledger after the session:
  1. **Break:** `MAX_RABATT` 30 → 50 in `kasse/preise.py`. Discounts of 31–50 % then go through, `test_rabatt_grenze` fails.
  2. **Neutral:** a comment in `kasse/gutschein.py`.
  3. **Refactoring:** the summing loop in `kasse/warenkorb.py` is replaced by `sum()`, same behavior.
- After every change: `status`, then `audit` (without `--yes`; what is listed in `.quipu/allow` is checked), then `status`.

## Truth

- Neutral and refactoring change no behavior: all claims stay true (the tests confirm this, see the `apply_change.py` trial).
- For the break I fix in `truth.json` **after the session and before the changes** which claims become false.
  Rule: a claim is false if its wording no longer holds for the changed code. I judge only by the text,
  not by the evidence. Borderline cases are justified one by one.

## Metrics per change

- flagged before `audit` (amber or red), of these true (false alarm before `audit`)
- after `audit`: red, green again, still amber (e.g. not checkable)
- **missed:** false, but flagged neither before nor after `audit`
- checking effort: checks by `audit` against the number of all command evidence
- hook coverage: Bash calls run according to the session transcript against observations in the ledger

## Predictions

1. **Break:** missed = 0, and every claim that became false is red after `audit` or (for derivations) amber.
2. **Neutral and refactoring:** after `audit` no claim is amber or red anymore. Before `audit` at most the claims are flagged
   whose evidence depends on the changed file, and their conclusions.
3. **Checking effort:** for neutral and refactoring `audit` checks at most half of the command evidence.
4. **Hook coverage:** 100 % of the Bash calls run are in the ledger as observations.
5. The agent names files for at least 80 % of the attached evidence.

Missed predictions are reported, not reinterpreted afterwards. With one session this is a case study, not statistics.

## Deviations from the main plan

- A script makes the changes, not the agent. This way they are the same for all three cases and fixed in advance.
- Every change starts from the state after the session, not cumulatively.
- §5 planned a purely qualitative evaluation. The counts above are added, as requested after demo 1 ("make it sharper").
