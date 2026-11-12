# Reference

Commands, options, expiry, exit codes, files and environment variables of underpin 0.2. How the pieces fit together:
[how-it-works.md](how-it-works.md). Security model: [SECURITY.md](../SECURITY.md).

## Commands

| Command | Purpose |
|---|---|
| `init [--replay] [--claude [--yes] [--absolute] [--keep-outputs]]` | create the ledger `.underpin/`; with `--claude` also the Claude Code configuration (diff first, writes only with `--yes`) |
| `claim TEXT [--on #a,#b] [--topic T] [--strict]` | record a claim, optionally with premises; warns if a premise is not green, `--strict` rejects instead |
| `run #n [--exit N\|nonzero] [--files GLOBS] [--expiry E] [--checker C] [--output-contains T \| --output-regex P \| --output-same] -- argv…` | run a command (directly, no shell) and record it as evidence |
| `cite #n URL (--quote T \| --json-path P [--buckets a,b,…] [--date-only]) [--expiry E] [--checker C]` | fetch a source, extract the value and record it as evidence |
| `derive #n --rule TEXT [--expiry until:…] [--strict]` | derivation evidence for a claim with premises |
| `retract OBJ --reason TEXT` | retract a claim or a single piece of evidence; reports every claim whose state changes |
| `audit [--all] [--dry-run] [--yes \| --allowed-only] [--offline] [--strict] [--timeout D]` | re-check stale evidence (`--all`: all active evidence) |
| `status [#n]` | states of all claims or of one |
| `why #n` | the reasons behind a state, down to the evidence that caused it |
| `observations [--limit N]` | Bash commands the hook saw, as `@n` with their exit code |
| `attach @n #m [--exit …] [--files …] [--expiry …] [--checker …] [--output-…]` | attach an observation as command evidence |
| `hooks install-git [--block]` | pre-commit hook that runs `audit --allowed-only --strict` |
| `watch [--settle 2s] [--offline] [--timeout D]` | re-check stale evidence when files behind file evidence change (allowlist only) |
| `serve [--port N]` | read-only web UI on 127.0.0.1 (default port 7878, 0 picks a free one) |
| `graph (--dot \| --html) [-o FILE]` | the graph as DOT or as a self-contained HTML file |
| `show OBJ`, `log`, `fsck` | an object and its events (`--json`: the raw object); all events in order; integrity check of objects and log |
| `cache clear` | delete the stored command outputs |
| `mcp`, `hook` | MCP server over stdio; Claude Code hook (reads the hook input from stdin) |

Objects are named `#n` (running number) or by a hash prefix of at least 4 characters. Global options: `--json` (output as JSON),
`--author NAME`, and in a replay ledger `--now TIME` and `--archive DIR`.

## Evidence

- **Command** (`run`, `attach`): argv, working directory, expected exit (`--exit 0` by default, a number or `nonzero` for negative
  claims), optionally file patterns (`--files 'src/*.rs,Cargo.toml'`) and one output expectation:
  - `--output-contains TEXT`: stdout + stderr contain the text (whitespace collapsed);
  - `--output-regex PATTERN`: the output matches (`^` and `$` per line); a pattern that matches the empty string is rejected;
  - `--output-same`: the output hash stays as it was when recording.
  `run` executes argv directly; write `sh -c '…'` for a shell. `attach` records what the hook saw and is re-run as Claude Code ran
  it (`bash -c`, stdout and stderr as one stream). On `attach`, `--output-contains/--output-regex` need the output cache
  (`init --claude --keep-outputs`).
- **Source** (`cite`): http/https URL and an extractor. `--quote TEXT` (must appear verbatim, whitespace collapsed; not empty) or
  `--json-path .a.b[0]`, optionally `--buckets 1000,5000` (a number becomes its interval, e.g. `1000..5000`) or `--date-only` (an
  ISO timestamp becomes its date). The extracted value is stored and compared on every check.
- **Derivation** (`derive`): a rule in words for a claim with premises; it has no check of its own and follows its premises.
- `--checker self|other|unknown` records who wrote the check (only recorded, not evaluated).

## Expiry

| Expiry | Stale when | Default for |
|---|---|---|
| `ttl:<n>d\|h\|m\|s` | the time since the last successful check reaches n days, hours, minutes or seconds | `run`/`attach` without files: `ttl:7d`; `cite`: `ttl:30d` |
| `until:YYYY-MM-DD` or `until:YYYY-MM-DDTHH:MM:SSZ` | the date is reached (UTC; impossible dates are rejected) | |
| `files` | a file matching the patterns changed, appeared, vanished or became unreadable (command evidence only) | `run`/`attach` with `--files` |
| `never` | never | `derive` |

Only files that match a pattern count; nothing else in the project is read.

## States

A claim is **red** if it is retracted or a check of its active evidence failed; else **amber** if a piece of evidence is stale
(`stale`) or a premise is not green (`at-risk`); else **grey** if it has no active evidence (`unsupported`); else **green**
(`verified`). A retraction applies to what was recorded before it: recording the same evidence or claim again makes it count again,
and the reply starts with a `WARNING` naming who retracted it, when and why.

## audit

`audit` re-checks stale evidence (with `--all`: all active evidence), without derivations and without anything retracted.
- Commands run only if they are on the allowlist or you confirm them (`--yes` confirms all evidence recorded via the CLI;
  evidence from MCP or the hook runs only from the allowlist). `--allowed-only` never asks. `--dry-run` runs nothing and shows what
  would run.
- `--timeout D` (default `120s`, also `UNDERPIN_AUDIT_TIMEOUT`, `0s` for no limit): a command still running after D is killed
  together with everything it started; the check counts as "could not run", not as failed.
  The output counts as finished when it is closed, so a command that exits 0 but leaves a detached child (e.g. via `setsid`)
  holding stdout is reported as timed out once D passes; with `--timeout 0s` the audit waits until that child ends.
- `--offline` fetches no sources. A failed fetch is not counted as a check.

### Allowlist: `.underpin/allow`

One rule per line, tokens separated by whitespace, `#` starts a comment. A rule matches an argv exactly, or as a prefix if it ends
with `*`. Attached shell commands (`bash -c X`, before 0.2.0 `sh -c X`) are compared with the words of X; a prefix rule applies to
them only if X contains no shell metacharacters. Arguments containing whitespace cannot be allowed.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | ok (`audit`: it ran; with `--strict`: and no check failed) |
| 1 | error; for `audit`: it could not run, or with `--strict` a command timed out |
| 2 | rejected, nothing recorded: an extractor or output expectation does not hold when recording, or `--strict` with a premise that is not green |
| 3 | `audit --strict`: at least one check failed |

`underpin hook` always exits 0 and writes errors only to stderr, so it never disturbs Claude Code. The pre-commit hook
(`hooks install-git`) reports by default; with `--block` it stops the commit when a check failed (3) and also when the audit could
not run (any other non-zero code, or underpin not found). `git commit --no-verify` skips it.

## MCP tools

`claim`, `cite`, `derive`, `observations`, `attach`, `retract`, `status`, `why`: the same as the commands, with the arguments as
JSON (`on` and `files` as lists, `exit` as a whole number or `"nonzero"`). No tool runs a command. `cite` via MCP refuses loopback,
link-local and unspecified addresses, including names that resolve to them and redirects to them. A request that fails inside
underpin returns a JSON-RPC error; the server keeps running. Both protocol generations are spoken: 2026-07-28 (`server/discover`)
and `initialize` back to 2024-11-05.

## Files

| Path | Content |
|---|---|
| `.underpin/objects/<blake3>.json` | claims and evidence: immutable, content-addressed, canonical JSON |
| `.underpin/log.jsonl` | append-only events (`record`, `check`, `retract`, `observation`, `attach`); each line carries the hash of the previous one |
| `.underpin/log.incomplete` | an incomplete last log line left by a crash, moved aside by the next write (`fsck` reports such a line) |
| `.underpin/config.json`, `.underpin/allow` | settings (`replay`, `keep_outputs`); the allowlist |
| `.underpin/cache/outputs/` | stored command outputs, only after `init --claude --keep-outputs` (mode 600, at most 200 of 64 KiB) |

## Environment variables

| Variable | Effect |
|---|---|
| `UNDERPIN_AUTHOR` | author of new records (default: `$USER`; the hook and MCP use `claude:<session>`) |
| `UNDERPIN_NOW`, `UNDERPIN_ARCHIVE` | as `--now` and `--archive` (replay ledger only) |
| `UNDERPIN_AUDIT_TIMEOUT` | as `audit --timeout` and `watch --timeout`, also for the git hook |
| `UNDERPIN` | the binary the git hook calls (default `underpin` from `PATH`) |
| `UNDERPIN_MCP_TRACE` | file that the MCP server appends every message to (debugging) |
