This project was called quipu until 2026-11-06; commands here use the old name.

# quipu v0.2b – Specification: quipu speaks up by itself

As of 2026-10-25. Commissioned by the author. Deviations during the build are documented at the end under
"Deviations" and in the commit.

> Translated from German for v0.2.0. Command, flag and field names are given in their current English form
> (e.g. `--allowed-only` instead of `--nur-erlaubt`, `.quipu/allow` instead of `.quipu/erlaubt`); the content is unchanged.
> The German original is in the git history.

## Goal

The reference work becomes a watchman. quipu speaks up by itself:
- at the start of a session;
- when someone builds on shaky ground;
- before a commit.

To this end command evidence will also check the output, not only the exit code. Setting up Claude Code
takes one step.

**Not in v0.2b** (comes as v0.3, registered in advance):
- an executable check for derivations;
- alarms only on relevant fact changes.

**Unchanged:**
- The MCP server runs no commands.
- `audit` runs evidence from MCP and hooks only via the allowlist (`.quipu/allow`).
- No new crates. For regexes `regex-automata 0.4.18` is used directly. It is already in the tree via `globset`.

## 1 SessionStart hook

- `quipu hook` additionally handles `hook_event_name = "SessionStart"`, for all `source` values
  (startup, resume, clear, compact, fork).
- Output:
  `{"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": "…"}}`
  (format according to code.claude.com/docs/en/hooks, read on 2026-10-25).
- **Content:** claims that are red (refuted), stale or at-risk. In this order, within each by #n.
  - Retracted and grey claims are not included. Retracting is a decision, not an alarm.
  - One line per claim: `#n color [state] text`, the text cut to 90 characters.
  - Plus a header line with the counts and a footer line pointing to `quipu why #n` and `quipu audit`.
- **At most 15 lines.** Whatever does not fit is summarized as "… and N more (quipu status)".
- Everything green or no ledger in `cwd`: no output.
- Errors go to stderr only, the exit code is always 0 (as before).

**Acceptance:**
- Test: a ledger with red, amber, grey and retracted claims gives exactly the expected lines. ≤ 15 lines and ≤ 2,000 characters,
  also with 100 amber claims.
- Test: a green ledger and a directory without a ledger give an empty output.
- Demo 2b: after the break the session start shows the amber claims.

## 2 Warning when building on shaky ground

- `claim --on …` and `derive` (CLI and MCP) check the premises:
  - for `claim` the given ones;
  - for `derive` those of the claim.
- If a premise is not green, the reply starts with a clear warning:
  - `WARNING: builds on premises that are not green`;
  - per premise its line and the reasons as in `why` (at most 6 lines per premise);
  - then the suggestion: `Suggestion: re-check first (quipu audit), then record again.`
- The record still happens, the exit code is 0. In the JSON the warning is under `warning`.
- `--strict` (MCP: `strict: true`): no record, exit code 2 ("rejected") with the same warning.
  Via MCP the result then has `isError: true`.

**Acceptance:**
- Tests for CLI and MCP:
  - green premise: no warning;
  - amber premise: warning with the why and the suggestion, recorded;
  - with `--strict`: not recorded, log byte-identical, code 2.
- Demo 2b: `derive` on a conclusion over amber premises warns.

## 3 Automatic audit

- `quipu audit --allowed-only`: runs only commands that are listed in `.quipu/allow`.
  - It never asks.
  - Sources are fetched as before. `--offline` skips that.
- `quipu hooks install-git [--block]` writes `pre-commit` into the hooks directory of the git repo
  (`git rev-parse --git-path hooks`). The hook calls `quipu audit --allowed-only` and prints the result.
  - Default: it does not block, the exit code is 0.
  - With `--block`: exit 1 if a check fails in this run. The commit is then aborted.
  - If `quipu` is not in the PATH, the hook ends with a notice and exit 0.
  - A foreign `pre-commit` is not overwritten; that is an error with a hint.
  - quipu recognizes its own hook by a marker line and replaces it.
  - Limit: the working tree is checked, not the index (`git add -p`).
- `quipu watch [--settle 2s]`, optional:
  - It polls the working tree. Counted are path, length and modification time; `.git` and `.quipu` are left out; no new crate.
  - Once the tree has been quiet for `--settle` after a change, `audit --allowed-only` follows for the stale evidence.
  - Then one line per state change.

**Acceptance:**
- Tests:
  - `--allowed-only` does not run CLI evidence that is not allowed, not even with a terminal;
  - `install-git` creates the hook and replaces its own;
  - a foreign hook stays byte-identical.
- Test: a real `git commit` in a temp repo:
  - without `--block`: the commit succeeds, the message is visible;
  - with `--block`: the commit fails when a test breaks.
- Test `watch`: after a file change a piece of evidence is re-checked within a few seconds (time limit in the test).
- Demo 2b: the pre-commit hook catches the break.

## 4 Output matching

- `run` and `attach` (CLI and MCP) optionally take exactly one expectation about the output:
  - `--output-contains TEXT`: whitespace is collapsed as for quotes.
  - `--output-regex PATTERN`: regex-automata syntax, no lookaround.
  - `--output-same`: hash of the output as when recording.
- It is checked against stdout + newline + stderr (UTF-8, lossy).
- The evidence stores the expectation in the object (`output`). Without an expectation the object stays as before and its hash does not change.
- `ok` now means: the exit matches **and** the output matches.
- `why` names the expectation, `audit` the reason (`FAIL: output does not match`).
- `run` and `attach` only record if the expectation holds when recording. Otherwise exit code 2 ("rejected"), as for `cite`.
- For `contains` and `regex`, `attach` needs the output of the observation, but the log only stores its hash.
  Command outputs can contain secrets (env, tokens, logs). Therefore (condition set by the author):
  - The hook stores outputs **only after consent**:
    - `config.json` → `"keep_outputs": true`;
    - set with `quipu init --claude --keep-outputs`;
    - default: off.
  - Storage: `.quipu/cache/outputs/<hash>`, up to 64 KiB only, at most the last 200, with a `.gitignore`.
    The files have mode 600, the directories 700.
  - This is a cache, not part of the ledger. `fsck` ignores it.
  - **Only output matching reads it.** `serve`, MCP replies and `graph` never return it.
  - `quipu cache clear` deletes it. The README has a sentence on the risk.
  - Without the cache, i.e. without consent or when the output was evicted, `attach` with `contains`/`regex` is rejected.
    The hint names `quipu run`. `attach` with `--output-same` always works; the hash is in the log. Exception:
    observations with exit ≠ 0. Their hash refers to the shortened error text and is not comparable.

**Important for demo 2, case #6:** output matching alone does **not** catch #6.
- `kasse 19.99 30` still prints 13.99 after the break, with exit 0. The wrong part of #6 ("upper limit 30 %")
  is in no output of this command.
- Output matching only closes the gap if the evidence checks the output that carries the claim.
- Demo 2b therefore shows both:
  - **6a** "`kasse 19.99 30` prints 13.99" with `--output-contains 13.99`: stays green, rightly so.
  - **6b** "The upper limit is 30 %" with a command that prints the limit and `--output-regex '^30$'`:
    the exit stays 0 after the break; only output matching turns 6b red. Without matching 6b would stay green.
- Whether #6 counts as caught by this is the author's decision. Both readings are reported.

**Acceptance:**
- Test: a command with the same exit and a changed output:
  - with `contains`, `regex` or `same`: red after `audit`;
  - without an expectation: green.
- Test: object hashes of old evidence stay the same (existing test ledger, `fsck` ok).
- Test: if the expectation does not hold when recording, it is rejected and nothing is recorded.
- Test: `attach` with an expectation from the cache; without the cache it is rejected.
- Test: without consent the hook stores nothing. With consent the modes 600/700 apply, and `cache clear` empties the cache.
- Test: a secret in a kept output appears in no reply of `serve` (all endpoints) and
  in no MCP reply (all tools).

## 5 Setup in one step: `quipu init --claude`

- Creates the ledger if it is missing. Then two project-local files in the ledger root are merged:
  - `.mcp.json`: `mcpServers.quipu = {type: stdio, command: quipu, args: [mcp]}`;
  - `.claude/settings.json`: hooks `SessionStart`, `PostToolUse` and `PostToolUseFailure` (matcher `Bash`), `Stop`, each `quipu hook`.
- **Merge instead of overwrite:**
  - Foreign keys, servers and hooks are kept.
  - A hook counts as present if its `command` already calls `quipu hook`.
  - Invalid JSON is an error; nothing is written.
- Without `--yes` the command shows a line diff per file and writes nothing. With `--yes` it writes.
- `--absolute` registers the path of the running binary instead of `quipu`. That helps when the shell's PATH is missing (fish).
- **The global configuration is never touched:**
  - quipu only reads and writes `<root>/.mcp.json` and `<root>/.claude/settings.json`.
  - If the ledger root is `$HOME`, `<root>/.claude` counts as global. The same applies to `$CLAUDE_CONFIG_DIR`.
    In both cases it is rejected.

**Acceptance:**
- Tests, each with `HOME` and `CLAUDE_CONFIG_DIR` on temp directories that contain a `settings.json`:
  - without `--yes` nothing changes;
  - with `--yes` both files are right;
  - foreign entries stay;
  - a second run changes nothing;
  - the files under `HOME` and `CLAUDE_CONFIG_DIR` are byte-identical afterwards;
  - root = `HOME` is rejected.

## Demo 2b (no tokens, scripted)

`experiments/demo2b-scripted/run.sh` on a copy of the demo 2 ledger (`data/demo2/session/project`, to `data/demo2b/`):

1. `git init` and a commit, `quipu hooks install-git --block`.
2. Record 6a and 6b with `quipu run` and output matching.
3. Apply the break (`experiments/demo2-coding-session/apply_change.py break`).
4. Session start: feed a SessionStart payload to `quipu hook`. The output shows the amber claims.
5. `quipu derive #9 …`: the warning appears.
6. `git commit -a`: the hook checks, reports the failures and aborts the commit.
7. Result: states before and after, 6a green and 6b red.

The result is in `experiments/demo2b-scripted/RESULTS.md`.

## Live test with Claude Code (only after approval)

- A test plan for the SessionStart and Stop hooks is included, with an isolated configuration and estimated tokens.
- Before any token usage the work stops. The author decides whether to renew the isolated login or to run the test on the notebook.

## Deviations

Added during the build, as of 2026-10-25.

1. **`audit --strict` ends with exit 3, not 1.** In quipu exit 1 means "error", e.g. when there is no ledger. The git hook has to
   tell "check failed" apart from that: it only blocks on 3; on other codes it reports and lets the commit through.
2. **`audit` also checks repaired failures.** So far a piece of evidence only counted as stale if its files had changed since the last
   *successful* check. If the files returned to the old state after a failure, it stayed red until someone ran
   `--all`. A test of the git hook showed this (break, commit blocked, repaired, commit). Now file evidence is also
   stale if its last check failed and its files have changed since.
3. **`init --claude` writes merged files with sorted keys.** `serde_json` is built without `preserve_order`;
   the canonical JSON of the objects needs the sorting. The diff shows the reordering beforehand. A file that is already set up
   is not rewritten.
4. **Cache only after consent** (condition set by the author), see §4. `attach --output-same` works without it.
5. **6b in demo 2b reads the limit from the source code** (`grep`). In the project no command prints the limit from its behavior with exit 0.
6. **"Not even with a terminal"** (§3) is only ensured in the code: with `--allowed-only` the confirmation prompt is never called. The test runs without a terminal.
7. **`watch` only reacts to file changes.** Evidence that goes stale through the passage of time (`ttl`) triggers no run.
8. **Warning:** at most 7 lines per premise (the claim's line + 6 reasons), then a pointer to `quipu why`.
9. **Failed observations:** the hook stores the error text without the line `Exit code N`. Claude Code shortens it in the middle
   for long outputs.
10. **Demo 2b:** the script deletes Python bytecode and switches it off. In the first run an outdated `.pyc` made the tests look green
   after the break (see `experiments/demo2b-scripted/RESULTS.md`).
