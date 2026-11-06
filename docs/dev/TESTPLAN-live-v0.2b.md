This project was called quipu until 2026-11-06; commands here use the old name.

# Test plan: SessionStart and Stop hook live with Claude Code (v0.2b)

As of 2026-10-25. **Not run.** The test uses tokens. The isolated login in `~/.quipu-spike-claude` has been deleted.
The author decides:
- (a) re-login the isolated configuration and the run is started on the development machine, or
- (b) run the test on the notebook.

> Translated from German for v0.2.0. Since the test has not been run yet, the prompt in `experiments/demo2b-scripted/live.sh` was translated
> to English as well; the success criteria are unchanged.

## What is open

| Question | So far |
|---|---|
| Does the `additionalContext` of the SessionStart hook reach the model, and does it understand the list? | only tested with a reconstructed input |
| Does the `Stop` hook fire, what does its payload look like, and is `systemMessage` shown? | unchecked since v0.1 |

## Setup (`experiments/demo2b-scripted/live.sh`)

- **Project:** a copy of `data/demo2b/project`, state after demo 2b.
  - 4 red claims, 2 amber; the break is not committed.
  - So the summary has content.
- **Configuration:**
  - `CLAUDE_CONFIG_DIR=~/.underpin-spike-claude` (default of `live.sh`) and `--setting-sources ""`.
  - `--settings` only with the SessionStart and Stop hooks;
  - `--mcp-config` with `--strict-mcp-config`.
  - The real `~/.claude` is not used. The script aborts if the configuration points to it.
- **Trace:** a wrapper (`hook.sh`) writes every hook input to `hook-in.jsonl` and every output to `hook-out.jsonl`.
  Checked with a `claude` stub without tokens: the wrapper passes the summary through. **Unchecked:** whether Claude Code accepts `--tools ""` (no built-in tools).
- **Tools:**
  - no shell (`--tools ""`);
  - only `mcp__quipu__claim` allowed;
  - at most 6 turns, budget limit via `--max-budget-usd`.
- **Task:**
  1. List the numbers that quipu reported as not green at the start.
  2. Record a claim without evidence. It is grey and comes from this session, so the Stop hook has to report it.

## Success criteria (fixed in advance)

1. `hook-in.jsonl` contains a `SessionStart` event with `source: startup`. `hook-out.jsonl` contains the summary for it.
2. The model's answer to task 1 names exactly the numbers from the summary that exist at run time:
   - red: #1, #5, #8, #23;
   - amber: #9, #10.
   - Naming only some of them or "no report" counts as a failure.
3. `hook-in.jsonl` contains a `Stop` event. `hook-out.jsonl` contains a `systemMessage` with the new grey claim for it.
4. Whether `systemMessage` shows up in `session.jsonl` is reported. That is not a success criterion, only an observation.

## Estimate

- **Model:** Sonnet 5.5.
- **Tokens** (from the spike of 2026-10-24: 10 turns, 0.06 USD):
  - about 3–4 turns;
  - input without cache reads plus output ≈ 12,000 (of which ≈ 10,000 cache writes and 1,000 output);
  - ≈ 60,000 cache reads.
- **Cost:** ≈ 0.04 USD.
- **Abort:** budget limit `--max-budget-usd 0.20`.
  - The run stops if input without cache reads plus output exceeds 24,000 or the cost exceeds 0.08 USD (more than twice the estimate).

## On the notebook (variant b)

```
cd underpin && cargo build --release
sh experiments/demo2b-scripted/run.sh   # demo 2b without tokens, creates data/demo2b
UNDERPIN_LIVE_CONFIG=$HOME/.underpin-test-claude sh experiments/demo2b-scripted/live.sh claude-sonnet-5-5 0.20
```

`UNDERPIN_LIVE_CONFIG` points to a separate, freshly logged-in configuration directory, not to `~/.claude`.
Then send back `data/demo2b-live/` or look at the three files.
