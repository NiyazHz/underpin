This project was called quipu until 2026-11-06; commands here use the old name.

# quipu v0.1 – Specification (preregistered)

As of 2026-10-23. Approved by the author, revised after an independent review. The list of changes against the draft
is at the end. Deviations during the build are documented in the commit and in the results.

> Translated from German for v0.2.0. Command, flag and field names are given in their current English form
> (e.g. `--on` instead of `--auf`, `stale` instead of `fällig`); the content and all numbers are unchanged.
> Preregistered; the content is unchanged by the translation. The German original is `docs/VORGABEN-v0.1.md` at commit
> `f3f78c7`.

## 1 Motivation

Agents and humans pile up claims that rest on other claims, command outputs and sources.
When a premise disappears or goes out of date, nobody notices. quipu is a **"git for knowledge"**: a local,
immutable ledger of claims, evidence and dependencies. At any time it shows **why** a claim holds,
**what** depends on it and **which** evidence needs to be re-checked.

Our measurements show the opposite of a trust signal. In phase 1b/1c (10 models × 500 SWE-bench tasks)
evidence features did **not** predict whether a claim is correct:
- Three quarters of the wrong submissions had a fresh green check run.
- Whether the evidence was produced by the agent itself or by others did not improve the prediction.

quipu therefore promises **traceability, not truth**. Green means "backed, evidence reproducible,
premises intact, not retracted", not "true".

## 2 Goals and non-goals

**Goals v0.1**
1. Append-only, content-addressed ledger per project (`.quipu/`), git-friendly as text files.
2. Three kinds of evidence with an expiry class: command (optionally tied to files), source, derivation.
3. Dependencies, retraction with cascade (state "at-risk").
4. Expiry and `audit`: re-check evidence mechanically and safely.
5. `why`: the reason for every state. Graph view in green/amber/red/grey.
6. Structural capture via an MCP server and Claude Code hooks. The CLI is framework-independent.

**Non-goals v0.1**
- No truth prediction and no trust score from evidence features. The origin of the checker (own/other) is only recorded.
- No extraction of claims from free text.
- No multi-user sync, no remote, no merge.
  - **Conflicts between git branches** in the log are not resolved.
  - **`#n` is not stable across branches.** Only the hashes are stable.
- **`fsck` detects damage but does not protect against tampering.** Whoever can write can recompute the hash chain. There are no signatures.
- No LLM memory, no vector search, no web server.
- `audit` checks whether evidence is reproducible, not whether it is right.
- Deferred to v0.2:
  - track record (forecasts, `score`)
  - expiry class `version:`
  - `supersede`
  - `export --prolog`
  - proof evidence as its own type (in v0.1 as `run --files`)

## 3 Data model

**Storage:**
- `.quipu/objects/<blake3>.json`: canonical JSON with sorted keys, no whitespace; immutable.
- `.quipu/log.jsonl`: append-only. Every line carries `prev` (hash of the previous line), `time`, `author` and `channel` ∈ {cli, mcp, hook}.
- Writes happen under a file lock.
- `#n` is the running number of the record in the log.

**Objects contain only content, no time and no author.** Time and author are in the log event. Recording the same claim
twice yields one object and two events.

| Object | Fields |
|---|---|
| `claim` | `text`, `topic` (free tag), `depends_on: [hash]` (sorted) |
| `evidence` | `claim: hash`, `type` ∈ {command, source, derivation}, payload, `expiry`, `checker` ∈ {self, other, unknown} |

**Acyclicity:** `depends_on` contains hashes of objects that already exist. A cycle would require a hash fixpoint
and is therefore impossible. The log order is a topological order. The evaluation runs in one pass
in log order, written by hand.

**Payload per kind of evidence**

| Type | Payload | Check (when recording and on `audit`) | Default expiry |
|---|---|---|---|
| command | argv, cwd (relative to the root), `expected_exit` (a number or `nonzero`, default 0), optionally `files: [globs]` | Run it; passed if the exit code matches | `files` if given, else `ttl:7d` |
| source | URL (http/https only), extractor (see below), expected value | Fetch, extract, compare with the expected value | `ttl:30d` |
| derivation | rule text | no check of its own | `never` |

**Extractors for sources** (mechanical and deterministic):
- `--quote "<text>"`: the text occurs in the content. Whitespace is collapsed first.
- `--json-path <path>`: the value at a JSON path (e.g. `.tag_name`, `.[0].commit.committer.date`), compared as canonical JSON.
- Plus `--buckets a,b,c`: a number is mapped to its interval (< a, a–b, …). The interval is compared, not the number.
  This way exact star counts do not cause false alarms.
- Plus `--date-only`: ISO timestamps cut down to the date.

**Events:**
- `record(object)`
- `check(evidence, ok|failed, exit code or extracted value, hashes of the files and of the content)`. The first check when recording counts as a `check`.
- `retract(object, reason)`: the object is a claim or a single piece of evidence.
- `observation(argv, exit, output_hash)` from the hook and `attach(observation, claim)`.

**Expiry** is always measured against the **last successful check**:
- `ttl:<duration>`: time since the last successful check.
- `files`: the current file hashes differ from those of the last successful check.
- `until:<time>`: absolute end, for claims that become false through the mere passage of time (e.g. "last commit at most 30 days ago").
- `never`.

**Several pieces of evidence:** an **and rule** applies. Every piece of evidence that is not retracted must hold. A wrong piece of evidence is retracted
on its own; it is not covered up by a good one. Reason: contradicting evidence must not leave a claim green.

**States (derived, never stored)**

```
active_evidence(A,B) :- evidence(A,B), not retraction(B).
red(A)               :- retraction(A).
red(A)               :- active_evidence(A,B), last_check(B, failed).
stale(A)             :- active_evidence(A,B), expired_since_last_ok_check(B), not red(A).
unsupported(A)       :- claim(A), not has_active_evidence(A), not red(A).
problem(A)           :- red(A) ; stale(A) ; unsupported(A) ; at_risk(A).
at_risk(A)           :- depends_on(A,G), problem(G), not red(A).
verified(A)          :- claim(A), not red(A), not stale(A), not at_risk(A), not unsupported(A).
```

Colors: red = red (retracted or refuted), amber = stale or at-risk, grey = unsupported, green = verified. A check without running anything
(dry run) changes no state.

## 4 Commands and acceptance criteria

Rust CLI, binary `quipu`, crate `quipu-ledger`. Every output is also available as `--json`.

| Command | Acceptance criterion (automated test) |
|---|---|
| `init` | Second call: no error, nothing overwritten |
| `claim "<text>" [--on #a,#b] [--topic X]` | Prints `#n` and the hash. Same content gives the same object hash and a new event. An unknown premise is rejected |
| `run #n [--exit N\|nonzero] [--files <globs>] -- <command>` | Records evidence and the first check. Wrong exit ⇒ claim red. Negative case: `--exit 1` with exit 1 ⇒ green |
| `cite #n <url> (--quote T \| --json-path P [--buckets …] [--date-only]) [--expiry …]` | Fetched, extracted, expected value stored. Quote missing ⇒ rejected (exit 2) |
| `derive #n --rule "<text>"` | Rejected without `depends_on` |
| `attach <observation> #n` | Evidence with `channel=hook`, exit code from the observation |
| `retract #n\|<evidence> --reason T` | Prints all claims whose state changed. Chain A←B←C, retract A ⇒ B and C at-risk, nothing else changes. Retracting a wrong piece of evidence ⇒ claim no longer red |
| `status [#n]` | States agree with the `ascent` oracle (property test, random DAGs ≤ 300 nodes, random retractions, checks and expiry, ≥ 1,000 cases) |
| `why #n` | Every non-green state is traced back to a cause (retraction, failed check with value, expiry with reason, missing evidence). Test: cause reachable in every oracle case |
| `audit [--stale\|--all] [--dry-run] [--yes]` | See safety. A passed check makes stale green again and stores new hashes |
| `show`, `log` | read-only |
| `graph --dot` / `graph --html` | The HTML is a self-contained file without network access (library embedded). Colors as above |
| `fsck` | A flipped byte in an object or the log ⇒ error with location |

**Safety of `audit`:**
- Commands run **only** if they are on the allowlist `.quipu/allow` (exact argv or prefix), or after confirmation per command.
- `--yes` only confirms evidence with `channel=cli`.
- Evidence from **mcp or hook** is checked **as a dry run only** by default: it is reported but not run, unless it is on the allowlist.
- Sources are always fetched (http/https only, timeout, size limit 5 MB).

**Test and replay mode:** `audit --archive <dir> --now <time>` answers fetches from an archive
(URL × time → response) and sets the clock. This is only allowed in a ledger created with `init --replay`,
so real ledgers never get a faked time. The mode is needed for demo 1 and for tests without network.

**MCP server** (`quipu mcp`, stdio):
- Tools: `claim`, `cite`, `derive`, `attach`, `retract`, `status`, `why`.
- **No** tool runs commands.
- Command evidence only comes from hook observations (`attach`) or via the CLI.
- In v0.2 MCP accepts no resolution of type command.
- Acceptance: in an isolated test session Claude Code records a claim with an attached observation, and `status` via MCP agrees with the CLI.

**Claude Code hooks** (template; quipu changes no settings, they are registered by hand):
- `PostToolUse` on Bash writes an `observation`.
- `Stop` lists claims of the session without evidence.
- **Spike in M0:** does PostToolUse also fire for exit ≠ 0? Is the exit code in the payload? Tested only with an isolated configuration,
  never with the real `~/.claude`. If one of these fails, the author is asked before M3.

**Non-functional:**
- Linux, one binary.
- Network access only for `cite` and `audit`.
- `status` on 10,000 claims in under 1 s.

## 5 Measurement plan

### Demo 1: expiry and cascade on self-generated research (main measurement)

**Subject:** the 40 most-starred public GitHub repos with the topic `mcp-server`, selected by script on the selection day
and frozen. No private data.

**Base facts** (per repo, mechanically via `cite --json-path` from the GitHub REST API):

| Fact | Source and extractor | Expiry | reconstructible in the replay |
|---|---|---|---|
| latest release tag | `/releases/latest` `.tag_name` | ttl:14d | yes (release list with dates) |
| date of the last commit | `/commits?per_page=1` `.[0].commit.committer.date --date-only` | ttl:14d | yes (`?until=`) |
| star bucket | `/repos/o/r` `.stargazers_count --buckets 1000,5000,20000` | ttl:14d | no |
| license | `.license.spdx_id` | ttl:30d | yes (commits to LICENSE) |
| archived | `.archived` | ttl:30d | no |

200 base facts. "Actively maintained (last commit ≤ 30 days)" is **not** a base fact but a conclusion from the date,
with expiry `until:<date+30d>`. This captures the passage of time without a change in the source.

**Conclusions:**
- About 60, recorded by **agent A** via MCP, with `depends_on`.
- **At least half** depend on a volatile fact (release tag, commit date, star bucket). If the script finds before t0 that this does not hold, A adds more.

**Ground truth, against circularity:**
- **Agent B** (fresh, without access to the ledger or to `depends_on`) only gets the texts of the conclusions and the fact schema.
  For every conclusion it writes a machine-evaluable predicate over the fact table.
- A never sees the predicates.
- The truth script collects the facts independently of quipu (its own Python code) and evaluates the predicates.
- Fact schema, repo list, conclusions, predicates and truth script are committed **before t0**.

**Procedure:**
1. **Replay first** (backtest): t0 lies 12 weeks before the start. An archive reconstructs the API responses at t0, t0+2, +4, +8 and +12 weeks
   from the history. Facts that cannot be reconstructed (stars, archived) stay constant in the replay.
   Conclusions that depend on them are not scored in the replay.
2. A records at t0 in the replay ledger. Then `audit` (stale only) follows at every timepoint.
3. **Live as confirmation:** the same procedure with a real t0 (new A, new B, new preregistration of the same rules), inventory after 2, 4, 8 and possibly 12 weeks.

**Power and volume:**
- Before t0 a script estimates the change rate per fact over 2/4/8/12 weeks from the release and commit history of the 40 repos.
  From it follows the expected number of flipping conclusions.
- If the expectation is below 15, the number of repos is doubled to 80 before t0.
- Conclusions depend on each other through shared facts. Wilson confidence intervals therefore underestimate the uncertainty. A cluster bootstrap over repos is reported in addition.

**Comparison methods:**

| | Method | Flags |
|---|---|---|
| V0 | no ledger | nothing |
| V1 | TTL only | every conclusion whose facts are older than 14 days |
| **V1b** | re-check the facts, but without a graph | **all** conclusions whenever any base claim changed |
| V1c (reported only) | text reference | conclusions whose text contains the name of a repo with a changed fact |
| V2 | quipu | red or amber after `audit` |

**Metrics** (main timepoint 8 weeks):
- **K0** quality of `audit` on base facts: recall and precision of the failed checks against the fact changes found by the truth script.
  Only meaningful live; in the replay the value is 1 by construction.
- **K1** share of changed base facts.
- **K2** cascade recall: share of flipped conclusions that V2 flags. Wilson CI and cluster bootstrap.
  Reported over **all** conclusions (**main measure**) and over those with complete `depends_on`.
- **K3** false alarms: flagged conclusions that are still true according to their predicate. Absolute and as the ratios V2/V1b and V2/V1.
- **K4** completeness of `depends_on`: share of conclusions whose `depends_on` contains all facts read by B's predicate.
- **K5** checking effort: fetches by `audit` compared with a complete re-collection.

The main measure is K2 over all conclusions, because that reflects real use, including forgotten dependencies.

**Predictions** (replay, 8 weeks):
1. K1 ≥ 25 % for release tag and commit date together.
2. K2 (all) ≥ 0.85, K2 (complete) ≥ 0.95.
3. K3: 30–80 % of the V2 flags are false alarms.
4. False alarms V2 ≤ 0.5 × V1b.
5. K4 between 70 % and 95 %.
6. V1c reaches a recall below 0.7, so the text reference is not enough.

**Scoring of the replay** (disjoint and exhaustive, checked in this order):
1. **Not evaluable (final):** fewer than 10 scored conclusions have flipped by week 12. Then only K1/K4/K5 are reported,
   without a success claim. The README says so.
2. **Failure:** lower bound of the Wilson CI of K2 (all) < 0.70, or point value K2 (all) < 0.85.
3. **Partial success:** K2 (all) ≥ 0.85, but false alarms V2 > 0.5 × V1b.
4. **Success:** K2 (all) ≥ 0.85 and false alarms V2 ≤ 0.5 × V1b.

Evaluated at 8 weeks. If level 1 is reached at 8 weeks but not at 12, the scoring at 12 weeks applies.
**Live** counts as confirmation if it reaches the same scoring level. Otherwise both are reported without preferring one.

### Demo 2: coding agent session (qualitative)

- **Project:** a small example project created for the purpose.
- **Claims:** the agent records claims about the behavior, backed by test runs via the hook and `run --files`.
  At least one claim is negative (`--exit nonzero`).
- **Changes:** three planned code changes (one breaks something, one is neutral, one is a refactoring).
- **Reported:**
  - stale/at-risk per change
  - how many of them `audit` turns green again
  - false alarms
  - hook coverage: captured versus actual test runs according to the session transcript

## 6 Related work

- **Corollary** (pre-alpha, as of phase 1): JTMS, `valid_until`, retraction cascade. Persistence, MCP and graph are only on the roadmap.
  The core idea overlaps strongly. **Re-check before publishing.**
- **Particles:** append-only, retraction runs through provenance, MCP. Also close.
  quipu adds typed, **repeatable** evidence with expiry and `audit`.
- **fireweed-mcp** (`verify_receipts`): checks evidence receipts, but without a dependency cascade (according to its documentation, code not read).
- **Trackinizer:** graph with a `dependency_changed` cascade and UI, without checkable evidence and expiry classes.
- **Graphiti:** bitemporal LLM memory with invalidation of edges. A cascade onto derived claims is **not documented; I have not read the code**.
- quipu's own contributions:
  - capture by the harness instead of self-report where possible
  - safe re-checking
  - a preregistered measurement of cascade and expiry

## 7 Scope and milestones

| M | Content | Done when |
|---|---|---|
| M0 | Spec committed. Name check (done: `quipu-ledger` free on crates.io, PyPI and npm). Cargo skeleton. **Isolated hook spike** | spike result documented |
| M1 | Storage, log with hash chain, lock. `init/claim/cite/run/derive/retract/status/show/log/fsck`. Evaluation in log order | acceptance tests green, property test against `ascent` green |
| M2 | Expiry (ttl/files/until/never), `audit` with allowlist, dry run, replay mode, `why` | same |
| M3 | MCP server, hook templates, `attach` | isolated test session successful |
| M4 | `graph --dot/--html` | the file opens offline |
| M5 | Demo 1: selection, backtest of the change rate, A/B, preregistration, replay and evaluation | replay results report |
| M6 | Demo 2, README with FAQ (**no benefit numbers before demo 1**) | **v0.1 done** (local) |
| M7 | Demo 1 live, inventories | confirmation report, about 8–12 weeks after live t0 |

**Approved tools:** rustup stable (user-local, present: rustc 1.98.1).
Crates: `blake3`, `serde`, `serde_json`, `clap`, `rmcp`, `ascent` (dev dependency only), `proptest`, `tempfile`, `ureq` (HTTP with rustls),
`fs4` (file lock), `globset`. Embedded JS library for HTML: Cytoscape.js (MIT).
Anything beyond that is announced first.

## 8 FAQ for a skeptical interviewer (draft for the README)

- **"Isn't this make or DVC for claims?"**
  Related, on purpose. DVC tracks files → artifacts via hashes. quipu tracks claims with different kinds of evidence
  (source with extractor, command with expected exit, derivation), expiry over time, retraction as an event, and `why`.
  If you only have file artifacts, use DVC.
- **"Who maintains `depends_on`?"**
  Whoever records the claim, explicitly. quipu does not guess dependencies. Incomplete dependencies are the main weakness.
  Demo 1 measures them (K4), and the main measure includes forgotten dependencies.
- **"By your own data, green says nothing about true."**
  Right, and that is why quipu does not promise it. The value lies in amber and red: knowing what to re-check when something changes, and why.
- **"Why Datalog?"**
  The rules are recursive (risk propagates along chains) with stratified negation. Datalog is the smallest language that expresses this declaratively and
  terminates, and `why` is then simply the derivation tree. It is implemented by hand in one pass; `ascent` serves as a test oracle.
- **"Doesn't demo 1 rest on MCP self-report?"**
  Partly. A records the base facts via `cite --json-path`. quipu does the fetching and extraction itself; the agent only provides URL and path.
  The conclusions and `depends_on` are self-report, and that is exactly what is measured. The ground truth comes from predicates of a second, blind agent.

## 9 Rules for the build

- No push, no remote, nothing system-wide.
- No private data in code, tests, demos or the repo.
- Hook tests only with an isolated configuration.
- A short report after every milestone. Stop for real decisions.

## Changes against the draft

Decisions of the author:
- Track record moved to v0.2.
- Name check before M0, done.
- `why` and the evaluation by hand, `ascent` only as an oracle, `export --prolog` moved to v0.2.
- Tools approved for user-local installation.

Required changes from the review:
1. A/B separation against circularity, everything committed before t0.
2. V1b as a fair baseline (V1 stays, V1c in addition).
3. K0 and mechanical extractors (`--json-path`, `--buckets`, `--date-only`). "Active ≤ 30 days" becomes a conclusion with `until:`.
4. At least half of the conclusions volatile, backtest of the change rate, Wilson CI and cluster bootstrap, dependence of the conclusions stated.
5. K2 over all and over the complete conclusions, main measure "all". Final state "not evaluable (final)" at week 12.
6. `time` and `author` moved into the log event.
7. Expiry against the last successful check, new hashes in `check`.
8. Allowlist, confirmation, dry run for mcp/hook evidence, MCP without command execution.
9. `expected_exit`.
10. More honest related work, Particles and fireweed added, re-check Corollary before publishing.

Recommended changes:
- Scope reduced: `prove` → `run --files`, `version:` and `supersede` moved to v0.2.
- Replay first.
- Hook spike in M0.
- Non-goals added.
- And rule for several pieces of evidence.
- First check when recording.
- Acyclicity stated explicitly.
- README without benefit numbers.
- FAQ.

Own additions:
- Replay mode (`--archive/--now`, only in ledgers created with `init --replay`).
- Retraction of single pieces of evidence.
- Expiry class `until:` (originally `bis:`).
- Predictions 2 and 5 adapted to the new measures, prediction 6 new.
- With < 15 expected flips the number of repos is doubled to 80.
- `attach`, `show` and `log` stay although they are not on the recommended list: the hooks need `attach`; `show` and `log` are read-only.

## Deviations during the build

- **M1:** with the JSON extractor `cite` uses `--json-path <path>` instead of `--json <path>`, because `--json` is the global option for JSON output.
- **M1:** instead of `fs4` quipu locks with `std::fs::File::lock` (stable since Rust 1.89). One dependency less.
- **M1:** when the same content is recorded again, it gets a new number `#n`. `status` shows the first number of the object.
- **M1:** `run` executes argv directly, without a shell. Whoever needs a shell writes `-- sh -c '…'`. The command's output goes to stderr.
- **M2:** `until:` is absolute. A passed check does not lift the expiry; the claim has to be recorded again.
- **M2:** if fetching a source fails during `audit` (network, HTTP error), no check is recorded. It is reported as "not counted", not as "refuted".
  If the extractor no longer applies (quote or path missing), that counts as a failed check.
- **M2:** a command that cannot be started during `audit` counts as a failed check.
- **M2:** `--now`/`--archive` (also via `QUIPU_NOW`/`QUIPU_ARCHIVE`) apply to all commands in the replay ledger, not only to `audit`. Agent A has to be able to record at t0.
  Time must not go back behind the last record.
- **M2:** without a terminal and without `--yes`, CLI evidence is not run by `audit` unless it is on the allowlist.
- **M3:** additional MCP tool and CLI command `observations` (lists @n). Without it an agent cannot know which observation to attach.
- **M3:** observations store the shell command. `attach` records it as argv `sh -c <command>`. The allowlist then compares the words of the command.
  Prefix rules (`… *`) only apply without shell metacharacters, otherwise only exact equality.
- **M3:** `attach` collects file hashes when attaching, not at the time of the observation. If files change in between, the evidence is imprecise.
- **M3:** the MCP server is dual-era: modern 2026-07-28 (`_meta`, `server/discover`, `resultType`) and legacy `initialize` for 2025-11-25 down to 2024-11-05.
  It is hand-written instead of using `rmcp`.
- **M3:** the hook does not observe quipu's own `quipu …` calls, so they do not fill the log.
- **M4:** the HTML view shows only claims as nodes. Evidence and reasons are in the info panel on click.
  The rendering in a browser is **not checked**; there is no browser on the machine. Checked are structure, escaping and that nothing is loaded from elsewhere.
- **M3:** client test on 2026-10-24 with Claude Code 2.1.310 in an isolated configuration successful (`docs/dev/SPIKE-hooks.md`).
  Claude Code speaks the modern era (`server/discover`, 2026-07-28). The `Stop` hook is unchecked.
- **M5:** a script records the base facts, not agent A. A delivers its conclusions as JSON, a script records them via the CLI (variant b).
  Following the power rule it became 80 repos and 120 conclusions. Result: `experiments/demo1-research-aging/RESULTS.md` (partial success).
- **M7 dropped** (decision of the author, 2026-10-24): no live run of demo 1. Reasons: 8–12 weeks are too long, and
  quipu is developed further after demo 1, so a live run would measure a version that no longer exists.
  Consequence: the replay is **not confirmed live** and K0 is not measured. The README says so.
  A live run will be preregistered again after v0.2 at the earliest.
- **M6:** `--files` takes several patterns separated by commas. `run` and `attach` reject a pattern that matches no file when recording: the evidence would otherwise never expire. Found in the trial evaluation of demo 2.
