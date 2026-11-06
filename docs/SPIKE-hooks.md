This project was called quipu until 2026-11-06; commands here use the old name.

# Spike: Claude Code hooks for command observations (M0)

As of 2026-10-23, Claude Code 2.1.309. Translated from German for v0.2.0; names of quipu tools and fields are the current ones.

## Questions

1. Does `PostToolUse` fire for exit ≠ 0?
2. Is the exit code in the payload?

## Finding according to the official documentation (code.claude.com/docs/en/hooks, read on 2026-10-23)

- `PostToolUse` only runs after a **successful** tool call. For Bash, `tool_response` contains the fields
  `stdout`, `stderr`, `interrupted` and `isImage`, but **no exit code**. Success means exit 0.
- For exit ≠ 0, **`PostToolUseFailure`** fires instead. Its fields are `error`, `is_interrupt` and `duration_ms`.
  The first line of `error` reads `Exit code N`. If it is missing, the shell could not start and the exit counts as unknown.
  Long outputs are shortened in the middle.
- Common fields: `session_id`, `transcript_path`, `cwd`, `tool_use_id`, `hook_event_name`, plus `agent_id` when a subagent makes the call.

## Consequence for M3

The hook subscribes to **both** events and creates `observation(argv, exit, output_hash)`:
- `PostToolUse`: exit = 0, output hash over stdout + stderr.
- `PostToolUseFailure`: exit = N from the first line, else `null`. The output hash refers to the (possibly shortened) error text and counts as not comparable.

Limits:
- `cmd || true` reports exit 0.
- Background commands (`run_in_background`) have no final result. They are recorded with `exit: null`.

## Empirical check (2026-10-24, Claude Code 2.1.310, one run)

Isolated configuration `CLAUDE_CONFIG_DIR=~/.quipu-spike-claude`, `claude -p` with `--setting-sources ""`,
`--settings` (hooks), `--mcp-config` + `--strict-mcp-config`, model Sonnet 5.5, 7 prescribed steps.
The real `~/.claude` stayed untouched (checksum of `settings.json` identical before and after).

Observed:
- **Hooks:** `ls fehlt.txt` triggers `PostToolUseFailure`, `error` starts with `Exit code 2`. `echo spike-ok` triggers
  `PostToolUse`; `tool_response` contains no exit code. This confirms the documentation.
  Additional fields in the payload: `prompt_id`, `permission_mode`, `effort`, `duration_ms`.
- **MCP era:** Claude Code speaks the modern era: first `server/discover` with `_meta`
  `io.modelcontextprotocol/protocolVersion = 2026-07-28`, `clientInfo` and `clientCapabilities`
  (roots, elicitation, extension tasks). Then `tools/list` and 6 × `tools/call`, no `initialize`.
- **Session:** `CLAUDE_CODE_SESSION_ID` arrives in the MCP server and equals `session_id` in the hook payload.
  Records via MCP and hook therefore carry the same author `claude:8c50287e`.
- **Flow:** observations → claim → attach (`exit: nonzero`) → claim → attach → status, all successful.
  Both claims are green, `fsck` ok.
- **Not observed:** whether the `Stop` hook fired. All claims were green, so it would have produced no message,
  and its payload was not traced. It remains **unchecked**.

Usage: 18 input, 9,145 cache-write, 164,867 cache-read and 639 output tokens, 10 turns, 0.06 USD.
