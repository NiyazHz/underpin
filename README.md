<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo/mark-dark.svg">
    <img src="docs/images/logo/mark-light.svg" alt="" width="36" height="36">
  </picture>
  underpin
</h1>

[![CI](https://github.com/NiyazHz/underpin/actions/workflows/ci.yml/badge.svg)](https://github.com/NiyazHz/underpin/actions/workflows/ci.yml)
**Status: experimental, v0.2.** Data format and CLI may still change.

**A claim–evidence ledger for AI agents (CLI · MCP · hooks).** underpin records what a claim rests on (commands, sources, other claims), re-checks that evidence
when it goes stale, and tells you which conclusions are shaky when a premise breaks. It is built for AI coding agents and the
people who work with them, and it plugs into Claude Code via MCP and hooks.

![underpin serve replays a small ledger: claims turn green as evidence comes in, then a retracted exchange rate turns the claims built on it amber; the 2D view shows why](docs/images/replay.gif)

*A small example ledger (a currency converter, ECB rates of 2026-11-03 via frankfurter.dev): the timeline replays how claims get
their evidence, then a reviewer retracts the USD rate (#1) and the cascade travels up to "Release 0.3 can ship". The 2D view
shows the claim in the middle and its retracted premise underneath.*

## Quickstart

Needs Rust (stable, 1.89 or newer). The web UI is prebuilt and embedded; Node is not needed. Building takes a few minutes.

```sh
cargo install --git https://github.com/NiyazHz/underpin    # or: cargo install --path . in a clone
```

A small project: `discount.txt` holds a discount, and `check.sh` passes as long as it is at most 30.

```console
$ mkdir underpin-demo && cd underpin-demo
$ echo 30 > discount.txt
$ printf '#!/bin/sh\n[ "$(cat discount.txt)" -le 30 ]\n' > check.sh
$ chmod +x check.sh
$ underpin init
ledger created: …/underpin-demo/.underpin
$ underpin claim 'The discount is capped at 30 %'
#1
#1    grey  0a13ff57  [unsupported]  The discount is capped at 30 %
$ underpin run '#1' --files discount.txt -- ./check.sh
evidence #2 dae298ac: check passed
#1    green 0a13ff57  [verified]  The discount is capped at 30 %
$ underpin claim 'ripgrep is released under the Unlicense'
#3
#3    grey  b32cbb6d  [unsupported]  ripgrep is released under the Unlicense
$ underpin cite '#3' https://api.github.com/repos/BurntSushi/ripgrep --json-path .license.spdx_id --expiry ttl:30d
evidence #4 be253513: check passed
#3    green b32cbb6d  [verified]  ripgrep is released under the Unlicense
$ underpin claim 'Release 1.2 can ship' --on '#1,#3'
#5
#5    grey  15e2a66c  [unsupported]  Release 1.2 can ship
$ underpin derive '#5' --rule 'discount cap tested, dependency license checked'
evidence #6 c06d1bc4: derivation, no check of its own
#5    green 15e2a66c  [verified]  Release 1.2 can ship
$ underpin status
#1    green 0a13ff57  [verified]  The discount is capped at 30 %
#3    green b32cbb6d  [verified]  ripgrep is released under the Unlicense
#5    green 15e2a66c  [verified]  Release 1.2 can ship
```

Now someone raises the discount:

```console
$ echo 45 > discount.txt
$ underpin status
#1    amber 0a13ff57  [stale]  The discount is capped at 30 %
#3    green b32cbb6d  [verified]  ripgrep is released under the Unlicense
#5    amber 15e2a66c  [at-risk]  Release 1.2 can ship
$ underpin audit --yes
1 evidence considered, 1 checked, 1 failed.
evidence #2 dae298ac: FAIL: exit 1  (files changed since last successful check on 2026-11-03T15:04:51Z: discount.txt)
State changes (1):
#1    red   0a13ff57  [refuted]  The discount is capped at 30 %
$ underpin why '#5'
#5    amber 15e2a66c  [at-risk]  Release 1.2 can ship
  - evidence #6 (derivation: discount cap tested, dependency license checked): follows from the premises (no check of its own)
  depends on:
    #1    red   0a13ff57  [refuted]  The discount is capped at 30 %
      - evidence #2 (command: ./check.sh): check on 2026-11-03T15:04:52Z FAILED, value 1, expected exit 0
      - evidence #2 stale: files changed since last successful check on 2026-11-03T15:04:51Z: discount.txt
```

The hashes are deterministic, the timestamps will be yours. The `cite` step needs network access (GitHub API).

`underpin serve` opens the read-only web UI at `http://127.0.0.1:7878`. `underpin graph --html -o graph.html` writes a self-contained graph file.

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
- **Hook:** every Bash command the agent runs is logged with its exit code as an observation `@n`. The hook records **no** claims by itself.
- **MCP:** the agent records claims (`claim`, `cite`, `derive`) and attaches observations as evidence (`observations`, `attach`).
- **Warning:** if `claim --on` or `derive` builds on a premise that is not green, the reply starts with `WARNING`, the reason and the
  suggestion to re-check first. It is still recorded; with `--strict` (MCP: `strict`) it is rejected.
- **Stop:** after each of the agent's turns (not on `/exit`) the `Stop` hook lists the claims this session recorded that are not
  green, again after every turn while they stay so. Nothing if the session recorded none or all of them are green.

Existing entries are kept and a second run changes nothing. underpin only writes the project-local files and refuses to touch the
global configuration (`~/.claude`, `$CLAUDE_CONFIG_DIR`). Templates for manual setup are in `docs/templates/`.
If your shell's PATH lacks `~/.cargo/bin` (common with fish), `--absolute` registers the full path of the binary.

## How it works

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
against the `ascent` Datalog engine in a property test with 1,000 random ledgers.

Storage is plain files you can commit and diff: `.underpin/objects/<blake3>.json` (immutable, content-addressed, canonical JSON) and
`.underpin/log.jsonl` (append-only, each line carries the hash of the previous one, plus time, author and channel cli/mcp/hook).
Because of that hash chain, two branches that both append to the log cannot be merged yet (see the roadmap).

## Why: green does not mean true

underpin promises **traceability, not truth**. Green means "backed and re-checkable". That is not modesty, it is what we measured
before writing any code:

- **Phase 1b** (`experiments/phase1b-swebench/`): 10 models × 500 SWE-bench Verified tasks, all with the same agent scaffold. Of the 4,924 submissions,
  1,410 (28.6 %) were wrong; of the 952 submissions whose agent explicitly claimed success, 22.9 % were wrong. A ledger flag
  "evidence not fresh" would have caught only **about a quarter (26 %)** of all 1,410 wrong submissions (25 % before the
  correction of the test-run detection): about three quarters of them had a fresh, green check run right before they were submitted.
- **Phase 1c** (`experiments/phase1c-swebench/`): whether that last check was the agent's own repro or the project's tests predicts almost nothing once you
  know the model and the task difficulty (Brier gain +0.0001; difficulty alone: 0.204 → 0.084). Null finding, preregistered.

So underpin's value lies in amber and red: knowing **what** to re-check when something changes, and **why**. Two demos test that,
both preregistered, with honest outcomes:

**Demo 1, research that ages** (`experiments/demo1-research-aging/`): 80 GitHub repos, 381 base facts (latest release, last commit, license, …) and 120
conclusions written by one agent; whether a conclusion still holds is decided by predicates from a second, blind agent. 12 weeks of
history were replayed. Result at 8 weeks: **partial success** by the preregistered scoring.
- underpin flagged **20 of 20** conclusions that flipped.
- It also flagged **40 that still held**. "Re-check everything" would flag 62, so underpin saves 35 % of the false alarms;
  the prediction was at least half. Most false alarms are "X is actively maintained": the commit date changes, the conclusion survives.
- The 20/20 is partly built into the replay (the check saw the same data as the truth, and the agent named 98 % of its dependencies).
  A live run was dropped, so the result is **not confirmed live**.

**Demo 2, a coding session** (`experiments/demo2-coding-session/`, `experiments/demo2b-scripted/`): an agent in Claude Code explored a small Python project and recorded 10 claims, backed
by test runs captured by the hook. Then the code was changed three times, each on its own copy. One session, a case study:

| Change | flagged | still flagged after `audit` | missed |
|---|---|---|---|
| Break (discount limit 30 → 50 %) | 9 of 10 | 5, all rightly | 0 (but 1 false claim turned green again, see below) |
| Comment only | 3 | 0 | 0 |
| Refactoring | 3 | 0 | 0 |

Here `audit` cleared every false alarm by itself, because every piece of evidence is a test it can simply re-run. Demo 2b replays the
same break without an agent: the session-start summary, the warning on `derive` and the blocking pre-commit hook all catch it. One claim
about a command's *output* stayed green after the break; output matching (`--output-contains/--output-regex/--output-same`) closes that
gap only if the evidence checks what the text asserts.

Results in full: `experiments/demo1-research-aging/RESULTS.md`, `experiments/demo2-coding-session/RESULTS.md`, `experiments/demo2b-scripted/RESULTS.md`, `experiments/phase1c-swebench/RESULTS.md`.

## Commands

| Command | Purpose |
|---|---|
| `init [--replay] [--claude [--yes] [--absolute] [--keep-outputs]]` | create the ledger `.underpin/`; with `--claude` also the Claude Code configuration |
| `claim TEXT [--on #a,#b] [--topic T] [--strict]` | record a claim, optionally with premises; warns if a premise is not green |
| `run #n [--exit N\|nonzero] [--files GLOBS] [--output-contains T \| --output-regex P \| --output-same] -- argv…` | run a command (no shell) and record it as evidence |
| `cite #n URL (--quote T \| --json-path P [--buckets a,b] [--date-only]) [--expiry E]` | fetch a source and record it as evidence |
| `derive #n --rule TEXT [--expiry until:…] [--strict]` | derivation evidence for a claim with premises |
| `retract OBJ --reason TEXT` | retract a claim or a single piece of evidence |
| `audit [--all] [--dry-run] [--yes \| --allowed-only] [--offline] [--strict]` | re-check stale evidence |
| `status [#n]`, `why #n` | states and their reasons |
| `observations`, `attach @n #m [...]` | commands seen by the hook, attach one as evidence |
| `hooks install-git [--block]` | pre-commit hook: `audit --allowed-only` before every commit; `--block` stops the commit when a check fails or the audit cannot run (`git commit --no-verify` skips it) |
| `watch [--settle 2s]` | re-check stale evidence when files change (allowlist only) |
| `serve [--port N]` | read-only web UI on 127.0.0.1 |
| `graph --dot\|--html`, `show`, `log`, `fsck`, `cache clear`, `mcp`, `hook` | graph export, inspection, integrity, cache, MCP server, Claude Code hook |

Every command accepts `--json`. Exit codes: 0 ok, 1 error (for `audit`: it could not run, or with `--strict` a command timed out),
2 rejected, 3 `audit --strict` with a failed check.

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

![underpin serve: 3D overview of 1,002 claims and evidence, and a 2D view explaining why a conclusion is at risk](docs/images/screenshot.png)

*Left: demo 1, 80 GitHub repos, 381 facts and 120 conclusions after 12 weeks of replayed history. Right: why a "ready to ship" claim
turned amber after a code change: the price tests and a discount check failed underneath it.*

`?fps=1` shows the frame rate. Building the UI yourself needs Node ≥ 22: `web/build.sh`, then `cargo build --release`.
The UI is tested end to end in Chromium (`web/e2e`, run in CI): timeline, filters, live updates during playback, 2D/3D switches.
Locally: `cargo build --release`, then in `web/`: `npx playwright install chromium` and `npm run e2e`.
To try it with many nodes: `cargo run --release --example synth_ledger -- /tmp/synth 10000`, then `cd /tmp/synth && underpin serve`.

## Security model

underpin assumes that the agent and the project are not adversarial. It keeps honest agents from running things by accident and makes
changes traceable; it is not a sandbox.

- **Nothing runs without consent.** `audit` runs a command only if it is on the allowlist `.underpin/allow` (exact argv or prefix
  ending in `*`) or after you confirm it. `audit --dry-run` shows what would run.
- **The allowlist is an ordinary project file.** Anyone who can write to the project can extend it: an agent with file or Bash
  access, or the author of a repository you cloned. Treat `.underpin/allow` like a Makefile and review it, especially in cloned repos.
- **`--yes` is per channel, not per author.** It confirms all evidence recorded via the CLI, including `underpin run` calls that an
  agent made through Bash.
- **The MCP server executes nothing.** None of its tools runs a command. Evidence recorded via MCP or the hook is only re-run from the
  allowlist. The git hook and `watch` use `--allowed-only` and never ask.
- **Observations can be forged.** `underpin hook` trusts its input: anyone who pipes made-up JSON into it creates an observation
  (exit code, output hash). Such a call is itself a Bash command and shows up in the log as an observation of its own.
- **`serve` is read-only and local:** binds to 127.0.0.1 only, accepts only GET/HEAD, checks the Host header against DNS rebinding,
  sends a strict CSP without inline scripts, renders user text only as text, runs no commands and fetches nothing.
  Other users **on the same machine** can still read the port; there is no access token.
- **Sources** are fetched over http/https only, with a timeout and a 5 MB limit; redirects (at most 5) are checked hop by hop.
  `cite` via MCP refuses loopback, link-local and unspecified addresses (`localhost`, `127.0.0.0/8`, `169.254.0.0/16`, `[::1]`,
  `fe80::/10`), whether literal, resolved from a name or reached by a redirect; other private networks are not refused.
  `audit` re-fetches every recorded source, those recorded via MCP with the same guard.
- **Output cache is opt-in.** For `attach --output-contains/--output-regex` the hook must keep command outputs, which can contain
  secrets. That only happens after `init --claude --keep-outputs`; outputs are stored unencrypted in `.underpin/cache/outputs/`
  (mode 600, directories 700, `.gitignore`d), at most 64 KiB each and the last 200. Only output matching reads them, never
  `serve`, MCP or `graph` (tested). `underpin cache clear` deletes them.
- **Integrity, not authenticity:** `fsck` detects damage to objects or the hash chain, but anyone who can write the files can rewrite
  the chain. There are no signatures.

See also `SECURITY.md`.

## Limitations

- One user, one machine. No sync, no merge; `#n` is not stable across git branches (hashes are).
- Claims are recorded explicitly. underpin does not extract claims from text and does not guess dependencies; forgotten premises are
  the main weakness.
- underpin sees that a premise changed, not whether the conclusion still holds; derivations cannot be re-run and only turn amber.
  That is the source of the false alarms in demo 1.
- The hook only sees Bash commands. Background commands have no exit code; `cmd || true` reports exit 0.
- A claim that asserts more than its evidence checks stays green. A re-run test is only as good as its run (in demo 2b a stale
  Python bytecode cache first made a break look green).
- An agent records claims only if it decides to. In a first live test (2026-11-03) an agent without any hint recorded none;
  with a hint it recorded eight. With the MCP instructions added after that test, an agent recorded claims without any hint
  (2026-11-05). That is one session, n = 1.
- Checked live with Claude Code: the PostToolUse hook and the MCP server (2026-11-03); the MCP instructions (2026-11-05, one
  session); the SessionStart summary reaches the agent (2026-11-06, one session; it named the refuted and at-risk claims when
  asked). Not yet checked live: the one-line SessionStart notice for the human and the Stop hook's message (only with
  reconstructed inputs), frame rates on a real GPU (only software rendering), the `graph --html` file in a browser.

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
| `docs/` | specifications (`SPEC-*`), results (`RESULTS-*`), hook spike, test plan, images |
| `experiments/phase1b-swebench/`, `experiments/phase1c-swebench/` | preregistered studies on SWE-bench trajectories (scripts and aggregates only, no raw data) |
| `experiments/demo1-research-aging/`, `experiments/demo2-coding-session/`, `experiments/demo2b-scripted/` | preregistered demos with scripts, recorded agent outputs and results |

The specifications and results were written in German during development and translated for v0.2.0; the German originals are in
the git history. The prompts and the demo 2 example project are translated too; each names the commit of the German original that
the recorded run used. Only recorded agent outputs stay in German, because they are measurement data: demo 1's conclusions and
predicates (explained in `experiments/demo1-research-aging/README.md`) and the ten demo 2 claims (translated in `experiments/demo2-coding-session/claims.json`).

## How this was built

underpin is the work of its author, Niyaz Huseyn-zada, and of AI agents. The author had the idea and set the scope, preregistered
every measurement before it ran, made every decision (what to build, what to drop, how to score the results) and approved every
push. Claude Code wrote most of the code, ran the experiments and drafted the reports. A coordinating agent session planned the
work and checked it; fresh reviewer agents reviewed the specifications and the release independently.
The agents worked under fixed rules: install nothing system-wide, never push without approval, preregister before looking at
results, and publish negative results too. Commits carry only the author's name; assume agent involvement throughout, as
described here. It was built under the principle it implements: what this README says underpin does or measured is backed by a
test, a script or a results file you can re-run, and the few live observations that cannot be re-run say so.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
The web UI bundles third-party JavaScript packages (React, three.js, Radix UI, lucide and others) under their own licenses, listed
in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). The embedded Cytoscape.js 3.30.2 is MIT-licensed, see `vendor/cytoscape/`.
