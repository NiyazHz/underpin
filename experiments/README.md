# Experiments

Each study was preregistered: its question, metrics and scoring were committed before the data was analyzed or the run started,
and the result is reported as it came out, negative or not. Raw data is not in the repository, except the small recorded demo 2 session.

| Study | Question | Result in one sentence |
|---|---|---|
| [Phase 1b](phase1b-swebench/) ([preregistration](phase1b-swebench/PREREGISTRATION.md), [tables](phase1b-swebench/results_tables_corrected.md)) | How often do coding agents submit wrong work, and would a flag "evidence not fresh" have caught it? (10 models × 500 SWE-bench Verified tasks) | 1,410 of 4,924 submissions (28.6 %) were wrong, but the flag would have caught only about a quarter of them (26 %): most had a fresh, green check right before submission. |
| [Phase 1c](phase1c-swebench/) ([preregistration](phase1c-swebench/PREREGISTRATION.md), [results](phase1c-swebench/RESULTS.md)) | Does the independence of that last check (own repro or the project's tests) predict whether a submission is right? | Null result: once model and task difficulty are known it adds nothing (Brier gain +0.0001). |
| [Demo 1, research that ages](demo1-research-aging/) ([preregistration](demo1-research-aging/PREREGISTRATION.md), [results](demo1-research-aging/RESULTS.md)) | 80 GitHub repos, 381 facts, 120 conclusions by one agent, truth by a second, blind agent; 12 weeks of history replayed. Are the conclusions that flip flagged, with fewer false alarms than re-checking everything? | Partial success: 20 of 20 flipped conclusions flagged, but also 40 that still held, 35 % fewer false alarms than re-checking everything (predicted: at least half); replay only, not confirmed live. |
| [Demo 2, a coding session](demo2-coding-session/) ([preregistration](demo2-coding-session/PREREGISTRATION.md), [results](demo2-coding-session/RESULTS.md)) | An agent in Claude Code records 10 claims about a small Python project; then the code is broken, commented and refactored. | The break was flagged with nothing missed and `audit` cleared every false alarm by itself; one claim about a command's output stayed green after the break. One session, a case study. |
| [Demo 2b, scripted](demo2b-scripted/) ([results](demo2b-scripted/RESULTS.md), [transcript](demo2b-scripted/output.txt)) | The same break without an agent: do the session-start summary, the warning on `derive` and the blocking pre-commit hook catch it? | All three catch it; output matching closes the gap of demo 2 only where the evidence checks what the claim says. |

## What you can re-run from a clone

- **Phase 1b and 1c:** the scripts and the aggregated tables are here; the trajectories (about 4.7 GB from the SWE-bench
  experiments repository) are not. `phase1b-swebench/download.py` fetches them into `data/`.
- **Demo 1:** the results files, the scripts and the recorded agent outputs are here. The replay itself needs the snapshot of the
  GitHub API responses it was run against (about 67 MB), which is not in the repository, so it cannot be re-run from a clone.
- **Demo 2 and 2b:** everything is here, including the recorded session ([demo2-coding-session/session/](demo2-coding-session/session/):
  the project with its ledger, and the transcript with local paths replaced by placeholders). After `cargo build --release`, both
  re-run without tokens: `uv run --no-project python -I experiments/demo2-coding-session/evaluate.py "$PWD/target/release/underpin"`
  prints `results_tables.md`, `sh experiments/demo2b-scripted/run.sh` prints `output.txt` (up to timestamps and the repository
  path). Only a new agent session (`demo2-coding-session/run.sh`) needs a Claude Code login and tokens.

## Names, paths and translations

- **Old name.** The project was called quipu until 2026-11-06. Documents and recordings from before keep the old name where it
  was part of what happened: commands such as `quipu audit`, the ledger folder `.quipu/`, the MCP tool names `mcp__quipu__*` in the
  demo 2 prompt. The scripts call the current binary `underpin` and rename `.quipu/` in their working copies.
- **Folders.** On 2026-11-06 the studies moved from the top level into `experiments/` (`phase1b/` → `phase1b-swebench/`,
  `phase1c/` → `phase1c-swebench/`, `demo1/` → `demo1-research-aging/`, `demo2/` → `demo2-coding-session/`, `demo2b/` →
  `demo2b-scripted/`), and the specifications, the v0.2 results, the hook spike and the live test plan into `docs/dev/`. Paths in
  the documents are the current ones; references into the git history (`git show <commit>:demo1/…`) keep the old paths.
- **Translation.** Everything was written in German during development and translated for v0.2.0; the German originals are in
  the git history. Names of commands, flags, fields, scripts and files are given in their current English form; content and
  numbers are unchanged. Per document:

| Document | Notes on the translation |
|---|---|
| `docs/dev/SPEC-v0.1.md` | Preregistered. E.g. `--on` was `--auf`, `stale` was `fällig`. Original: `docs/VORGABEN-v0.1.md` at commit `f3f78c7`. |
| `docs/dev/SPEC-v0.2a.md`, `SPEC-v0.2b.md` | API paths, parameters and flags in their current form (e.g. `--allowed-only` was `--nur-erlaubt`, `.quipu/allow` was `.quipu/erlaubt`). |
| `docs/dev/RESULTS-v0.2a.md`, `RESULTS-v0.2b.md`, `RESULTS-v0.2c.md` | Script names, test files and URL parameters are the current ones (`examples/synth_ledger.rs`, `web/measure/views.mjs`, `web/measure/motion.mjs`, `?style=matte\|satin\|flat`). |
| `docs/dev/SPIKE-hooks.md` | Names of tools and fields are the current ones. |
| `docs/dev/TESTPLAN-live-v0.2b.md` | Not run yet, so the prompt in `demo2b-scripted/live.sh` was translated as well; the success criteria are unchanged. |
| `phase1b-swebench/PREREGISTRATION.md` | The evidence labels were *frisch/veraltet/widersprochen/unbelegt*; here and in the scripts *fresh/stale/contradicted/unsupported*. |
| `phase1c-swebench/PREREGISTRATION.md`, `RESULTS.md` | `exploratory_quality.md` was `explorativ_guete.md`. `results_tables.md` was regenerated from the raw data with the translated script and is identical. |
| `demo1-research-aging/PREREGISTRATION.md`, `RESULTS.md` | `facts.py` was `fakten.py`, `conclusions.json` was `folgerungen.json`. The tables were regenerated with the v0.2.0 binary and are identical. The prompts are translated (originals at commit `fabde8e`); the agents' outputs stay German, see [demo1-research-aging/README.md](demo1-research-aging/README.md). |
| `demo2-coding-session/PREREGISTRATION.md`, `RESULTS.md` | `run.sh` was `lauf.sh`, `apply_change.py` was `aendern.py`, `evaluate.py` was `auswerten.py`, `truth.json` was `wahrheit.json`. The session ran on the German example project and prompt (commit `a8c002e`), and the texts name them as they were; they are now translated: `projekt/` → `project/`, package `kasse` → `checkout`, `preise.py` → `prices.py`, `gutschein.py` → `voucher.py`, `warenkorb.py` → `cart.py`, `MAX_RABATT` → `MAX_DISCOUNT`, tests likewise. The session ledger was converted to the v0.2.0 format (`.quipu/` → `.underpin/`, in `session/`) and the evaluation re-run with identical tables. The agent's ten claims stay German; translations in [claims.json](demo2-coding-session/claims.json), English glosses in brackets in the results. |
| `demo2b-scripted/RESULTS.md`, `output.txt` | `output.txt` is the transcript of a re-run with the 0.2.0 binary on the converted demo 2 ledger (2026-11-06): the same outcome as the recorded run, which differed only in the old name and the timestamps. The three claims the script adds are English; the other German lines are the demo 2 agent's claims, and paths such as `kasse/preise.py` are those of the recorded project. |
