This project was called quipu until 2026-11-06; commands here use the old name.

# quipu v0.2b – Results: quipu speaks up by itself

As of 2026-10-25. Spec and deviations: `docs/dev/SPEC-v0.2b.md`. Demo: `experiments/demo2b-scripted/RESULTS.md`.

> Translated from German for v0.2.0. Flags are given in their current English form; the test file names are the current ones.

## What works now

| Item | Implementation | Acceptance |
|---|---|---|
| 1 SessionStart | `quipu hook` returns a summary as `additionalContext` on `SessionStart`, empty when green | tests ✓, demo ✓, live **unchecked** |
| 2 Warning | `claim --on`, `derive` (CLI, MCP): WARNING with the why and a suggestion; `--strict`/`strict` rejects | tests ✓, demo ✓ |
| 3 audit hooks | `audit --allowed-only/--offline/--strict`, `hooks install-git [--block]`, `watch` | tests with a real `git commit` ✓, demo ✓ |
| 4 Output matching | `run`/`attach --output-contains/--output-regex/--output-same`; cache only after consent | tests ✓, demo: #6 in both readings |
| 5 `init --claude` | merges `.mcp.json` and `.claude/settings.json`, diff before `--yes`, never global | tests with their own `HOME`/`CLAUDE_CONFIG_DIR` ✓ |

## Tests

- **`tests/speak_up.rs` (then `tests/v02b.rs`): 15 tests, green.**
  - **SessionStart:**
    - exactly red (refuted), stale, at-risk;
    - without grey and retracted;
    - ≤ 15 lines and ≤ 2,000 characters with 101 problems;
    - empty when green and without a ledger.
  - **Warning:**
    - CLI and MCP;
    - with `--strict` the log stays byte-identical, code 2 or `isError`.
  - **audit:**
    - `--allowed-only` runs nothing foreign;
    - `install-git` creates the hook, replaces its own and leaves a foreign one byte-identical;
    - real `git commit`: reports, blocks with the option and turns green again after the repair;
    - `watch` checks after a file change.
  - **Output:**
    - with the same exit and a changed output, `contains`, `regex` and `same` turn red; without an expectation the evidence stays green;
    - if the expectation does not hold when recording, it is rejected;
    - the object format without an expectation stays as in v0.1;
    - `attach` without consent: no cache, rejection with a hint to `run`;
    - with consent: modes 600/700, `.gitignore`, `cache clear`.
  - **Secret:**
    - a stored output with a token appears in no reply of 9 MCP calls;
    - nor in `show`, `log`, `graph --dot/--html`;
    - nor in `serve`: all API endpoints for every node and five paths to the cache, also with `..` and `%2e%2e`.
  - **`init --claude`:**
    - unchanged without `--yes`;
    - foreign entries stay;
    - a second run changes nothing;
    - `--absolute` registers the path of the binary;
    - rejected: root = `HOME`, root inside `~/.claude`, `.claude` = `CLAUDE_CONFIG_DIR`, `.claude` as a link to the global configuration, and invalid JSON;
    - afterwards the global `settings.json` is byte-identical every time.
- **Earlier tests** (today `ledger_core`, `expiry_audit`, `hooks_mcp`, `graph_export`, `oracle`, `serve`, unit): all green. Clippy without warnings.
- **No new crate:** `regex-automata 0.4.18` was already in the tree via `globset`. `Cargo.lock` has only one more line.

## Unchecked

- Live with Claude Code: whether the SessionStart context and the Stop hook arrive and are taken into account. Test plan with estimate: `docs/dev/TESTPLAN-live-v0.2b.md`.
- Whether an agent follows the WARNING, i.e. runs `audit` first and only then continues.
- `watch` on large trees. It only polls the files behind file evidence, but the cost grows with the whole tree because it is walked.
- The "not even with a terminal" property of `--allowed-only` is only ensured in the code, not in a test.
