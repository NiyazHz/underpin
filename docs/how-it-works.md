# How underpin works

The model, the Claude Code integration and the web UI. Commands and options: [reference.md](reference.md).

## Claims, evidence, premises

Every claim is recorded together with its **evidence** and its **premises**:
- **command** with an expected exit code (or `nonzero`), optionally tied to files and to an expectation about its output;
- **source**: a URL plus an extractor (quote, JSON path, buckets, date). underpin fetches and extracts itself and stores the expected value;
- **derivation** from other claims, with a rule in words.

Every piece of evidence has an **expiry**: `ttl:14d`, `until:2026-12-31`, `files` (stale as soon as the files change) or `never`.

| Color | State | Meaning |
|---|---|---|
| green | verified | backed, evidence checked, premises intact, not retracted |
| amber | stale / at-risk | a piece of evidence has expired, or a premise is no longer green |
| grey | unsupported | no evidence |
| red | refuted / retracted | a check failed, or the claim was withdrawn |

States follow fixed Datalog-style rules (risk propagates along chains of premises), evaluated by hand in one pass and checked
against the `ascent` Datalog engine in a property test with 1,000 random ledgers. `why #n` walks the same rules backwards and names
the evidence or premise that caused a state; `audit` re-checks what is stale and reports every state that changed.

Green means "backed and re-checkable", not "true". That is what the studies in [experiments/](../experiments/README.md) measured
before any code was written: most wrong agent submissions had a fresh, green check right before they were submitted. underpin's
value lies in amber and red: knowing **what** to re-check when something changes, and **why**.

## Storage

Plain files you can commit and diff: `.underpin/objects/<blake3>.json` (immutable, content-addressed, canonical JSON) and
`.underpin/log.jsonl` (append-only, each line carries the hash of the previous one, plus time, author and channel cli/mcp/hook).
Because of that hash chain, two branches that both append to the log cannot be merged yet (see the roadmap). If a crash leaves an
incomplete last line, it is ignored with a warning and moved aside by the next write.

## With Claude Code

In your project:

```sh
underpin init --claude          # shows what it would add to .mcp.json and .claude/settings.json; writes nothing
underpin init --claude --yes    # creates the ledger and merges both files
```

Then:
- **Session start:** the agent gets a short summary of refuted, stale and at-risk claims (at most 15 lines), and you see one line
  such as `underpin: 1 refuted, 2 at risk – run underpin status`. If everything is green, nothing.
  If commands were observed but no claim was recorded yet, one line says so.
- **Agent guidance:** the MCP server sends short instructions that Claude Code puts into the agent's system prompt: what to record
  without being asked, to cite dated sources for time-bound values, that `attach` checks only the exit code (use `underpin run
  --output-contains` for output), and to call `status` before building on a claim. No file such as `CLAUDE.md` is written.
- **Hook:** every Bash command the agent runs is logged with its exit code as an observation `@n`. The hook records **no** claims by
  itself. An observation attached as evidence is re-run as Claude Code ran it: in `bash -c`, with stdout and stderr as one stream.
- **MCP:** the agent records claims (`claim`, `cite`, `derive`) and attaches observations as evidence (`observations`, `attach`).
- **Warning:** if `claim --on` or `derive` builds on a premise that is not green, the reply starts with `WARNING`, the reason and the
  suggestion to re-check first. It is still recorded; with `--strict` (MCP: `strict`) it is rejected.
- **Stop:** after each of the agent's turns (not on `/exit`) the `Stop` hook lists the claims this session recorded that are not
  green, again after every turn while they stay so. Nothing if the session recorded none or all of them are green.

Existing entries are kept and a second run changes nothing. underpin only writes the project-local files and refuses to touch the
global configuration (`~/.claude`, `$CLAUDE_CONFIG_DIR`). Templates for manual setup are in [templates/](templates/).
If your shell's PATH lacks `~/.cargo/bin` (common with fish), `--absolute` registers the full path of the binary.

Outside Claude Code, `underpin hooks install-git [--block]` re-checks stale evidence before every commit and `underpin watch`
whenever files change; both run only commands from the allowlist `.underpin/allow`.

## Web UI: `underpin serve`

- **3D overview:** evidence at the bottom, conclusions on top (height = dependency depth), grouped by agent, source or topic.
  Claims are spheres, evidence diamonds; cascade edges are colored. Click selects, double click flies there, `Home` returns to the
  overview, `R` toggles a slow rotation. Respects `prefers-reduced-motion`. Node style: `?style=matte|satin|flat` (default satin).
- **2D view:** premises and conclusions around a center as layered cards; the why path of the selection flows. Double click or the
  focus button re-centers, `Back`/Backspace goes back.
- **Sidebar:** a one-sentence summary in plain words with the next command to run (e.g. "At risk: 6 sources further down
  have not been re-checked for 10 months", `underpin audit --stale`); the root causes, i.e. the claims further down that actually
  triggered the state, with the full propagation path folded away; what the claim rests on (premises and evidence, one line
  each); how many claims depend on it; history and raw object (folded). Times are relative ("4 hours ago", exact time on hover),
  measured against the server's clock, which is the replay time with `--now`.
- **Timeline:** plays the log from the start; color changes travel up as a wave, so you see a retraction cascade. "Live" returns to
  the current state and resets the time range.
- **Filters:** state chips, author and time range ("Recorded in"); while one is active the bottom bar says
  "Filtered: N of M shown · Reset".
- **Live:** updates by itself when an agent records something (server-sent events).
- **Empty ledger:** instead of an empty scene it says that there are no claims yet, how many commands the hook observed (a count
  only, never their output) and how claims get in.

![underpin serve: 3D overview of 1,002 claims and evidence, and a 2D view explaining why a conclusion is at risk](images/screenshot.png)

*Left: demo 1, 80 GitHub repos, 381 facts and 120 conclusions after 12 weeks of replayed history. Right: why a "ready to ship" claim
turned amber after a code change: the price tests and a discount check failed underneath it.*

`?fps=1` shows the frame rate. Building the UI yourself needs Node ≥ 22: `web/build.sh`, then `cargo build --release`.
The UI is tested end to end in Chromium (`web/e2e`, run in CI): timeline, filters, live updates during playback, 2D/3D switches.
Locally: `cargo build --release`, then in `web/`: `npx playwright install chromium` and `npm run e2e`.
To try it with many nodes: `cargo run --release --example synth_ledger -- /tmp/synth 10000`, then `cd /tmp/synth && underpin serve`.
`underpin graph --html -o graph.html` writes a self-contained graph file instead.

## FAQ

**Isn't this make or DVC for claims?**
Related, on purpose. DVC tracks files and artifacts via hashes. underpin tracks claims with different kinds of evidence (source with
extractor, command with expected exit, derivation), expiry over time, retraction as an event, and `why`. If you only have file
artifacts, use DVC.

**Who maintains the premises?**
Whoever records the claim, explicitly. underpin does not guess dependencies.

**By your own data, green says nothing about true.**
Right, and that is why underpin does not promise it.

**Why so many false alarms in demo 1?**
underpin sees that a premise changed, but not whether the conclusion survives. Coarser facts ("commit age ≤ 30 days" instead of the date)
or conclusions with a checkable rule could reduce them; see the roadmap.

**Why a hand-written MCP server?**
It speaks JSON-RPC over stdio with a handful of methods and both protocol generations (2026-07-28 with `server/discover`, and legacy
`initialize` back to 2024-11-05). Pulling in an SDK would have brought an async stack into the MCP path, which stays as synchronous as
the CLI. The flip side: protocol changes have to be followed by hand.

**Why the name?**
A claim is only as good as what underpins it. Until 2026-11-06 the project was called quipu, after the knotted cords the Inca kept
records with; the idea was bookkeeping for claims, in the spirit of double-entry bookkeeping. The first logo, three knotted cords,
was from that time; the current one shows a claim (the green circle) resting on its evidence (the split rhombus). Recorded data and
preregistered documents from before the rename keep the old name.

**Why Datalog?**
The rules are recursive with stratified negation. The production code evaluates them by hand in one pass; the Datalog engine `ascent`
is only used in tests as an oracle.

## Roadmap

- **Replace / supersede:** record that a claim replaces an older one, instead of retracting and re-recording.
- **Ledger merge across branches:** combine two logs that both grew since a common entry.
- **Better measurements for derivations:** an executable check for derivations, and alarms only when a fact changes in a way that
  matters to the conclusion (both preregistered as v0.3).
- **A live run of demo 1** after v0.3, preregistered again.
- **Desktop app**, later.

## Repository layout

| Path | Content |
|---|---|
| `src/` | the CLI, ledger, evaluation, MCP server, hooks and `serve` |
| `web/` | the UI (React, three.js), prebuilt in `web/dist/`; browser measurement scripts in `web/measure/` |
| `tests/` | integration tests against the built binary, the Datalog oracle test |
| `experiments/` | the preregistered studies and demos, with scripts, recorded agent outputs and results ([overview](../experiments/README.md)) |
| `docs/` | this page, the [reference](reference.md), setup [templates](templates/), images; `docs/dev/` holds the specifications, the v0.2 results, the hook spike and the live test plan |
