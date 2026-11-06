This project was called quipu until 2026-11-06; commands here use the old name.

# Demo 2b: results (scripted, no agent, no tokens)

As of 2026-10-25. Spec: `docs/dev/SPEC-v0.2b.md`, script: `experiments/demo2b-scripted/run.sh`, full output: `experiments/demo2b-scripted/output.txt`.

> Translated from German for v0.2.0. The script was re-run with the v0.2.0 binary on the converted demo 2 ledger
> (2026-11-03); the outcome is the same, `output.txt` is the new English transcript. The three extra claims (6a, 6b, 6b-plain)
> are now recorded with English texts. The other German lines in `output.txt` are the ten claims the demo 2 agent recorded,
> shown as they are in the ledger (translations: `experiments/demo2-coding-session/claims.json`); paths such as `kasse/preise.py` are those of the recorded
> German project. Re-run once more after the translation of the example project (2026-11-03): identical apart from timestamps
> and the data folder name.

The basis is a copy of the ledger from demo 2: the agent's 10 claims, all green. Three claims are added that back case #6 separately.
Then the same break as in demo 2 follows (`MAX_RABATT` 30 → 50).

## The four checkpoints

| # | Checkpoint | Result | |
|---|---|---|---|
| 1 | The session start shows the amber claims | 10 stale, 2 at-risk, 14 lines | ✓ |
| 2 | `derive` on shaky ground warns | `derive #10` starts with WARNING and names #1 and #2 with the why and a suggestion. It is recorded anyway | ✓ |
| 3 | The pre-commit hook catches the break | 10 pieces of evidence checked, 4 failed, commit aborted (exit 1, still 2 commits) | ✓ |
| 4 | Output matching catches #6 | strictly read no, with separate evidence yes (see below) | ✓/✗ |

The states after the hook match demo 2:
- red: #1 (price tests), #5 (31 % is rejected), #8 (whole suite);
- amber (at-risk): #9 and #10;
- green: #6.

## Case #6, both readings

#6 reads: "`kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0." [the upper limit of 30 % is allowed; prints 13.99, commercially rounded, exit 0]

| Claim | Evidence | after the break |
|---|---|---|
| 6a "`kasse 19.99 30` prints 13.99" | the same command, `--output-contains 13.99` | green, rightly: the output stays 13.99 |
| 6b "The upper limit for discounts is 30 %" | `grep -oE 'MAX_RABATT.=.[0-9]+' kasse/preise.py`, `--output-regex '= 30$'` | **red**, exit 0, but the output is `MAX_RABATT = 50` |
| 6b-plain, the same text | the same command, exit checked only | green: without matching the gap remains |

- **Strictly read:** output matching alone does not catch #6. The command of #6 still prints 13.99 after the break, and the wrong part
  of the claim ("upper limit 30 %") is in no output of this command.
- **With separate evidence:** if the limit is backed on its own, output matching turns 6b red. The exit alone could not do that. This closes the gap
  "exit right, output wrong", but only if someone backs the claim so that the evidence checks what the text asserts.
- 6b reads the limit from the source code, not from the behavior. A command that prints the limit *from its behavior* with exit 0 is missing in the project.
  `kasse 19.99 31` would name the limit, but before the break it ends with exit 2; the exit already catches that (#5).

## A fault in the first run

In the first run all tests were green after the break; only 6b turned red.
- **Cause:** Python used an outdated `.pyc`. The break replaces `30` with `50`, the same number of bytes, within the same second as
  the last run. Python checks the bytecode only by file size and modification time in seconds, so the old code ran.
- quipu detected this correctly: all evidence was stale, all of it was re-run. The run itself was wrong.
- **Fixed in the script:** `__pycache__` is deleted and `PYTHONDONTWRITEBYTECODE=1` is set. The second run is the one reported.
- **Lesson:** a re-run test is only as good as its run. The case is listed in the README under limitations.

## Honestly limited

- No agent. SessionStart and the warning were triggered with reconstructed inputs or from the CLI.
  Whether an agent heeds the summary and the warning is **not** checked. Test plan: `docs/dev/TESTPLAN-live-v0.2b.md`.
- The truth comes from demo 2 (`experiments/demo2-coding-session/truth.json`). I recorded 6a, 6b and 6b-plain myself, with the break known.
