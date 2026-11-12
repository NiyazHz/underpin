# Changelog

All notable changes to underpin. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/) (pre-1.0: minor versions may break things).

## [0.2.0] – 2026-11-12

First public release.

### Changed (breaking)
- **Renamed from quipu to underpin** (2026-11-06): crate and binary `underpin`, ledger folder `.underpin/`, environment variables
  `UNDERPIN_*`, MCP server `underpin`, hook command `underpin hook`. There is no compatibility layer for the old name. Recorded
  data and preregistered documents from before keep it (explained in `experiments/README.md`, with a one-line pointer in each); the
  demo scripts call the new binary, and the recorded demo 2 ledger in the repository was converted to `.underpin/`.
- **Everything is in English:** CLI commands and flags, messages, hook and MCP texts, the web UI, docs and code.
  - Flags: `--auf` → `--on`, `--dateien` → `--files`, `--verfall` → `--expiry`, `--pruefmittel` → `--checker`,
    `--grund` → `--reason`, `--regel` → `--rule`, `--zitat` → `--quote`, `--json-pfad` → `--json-path`, `--stufen` → `--buckets`,
    `--datum-tag` → `--date-only`, `--ja` → `--yes`, `--streng` → `--strict`, `--trocken` → `--dry-run`, `--alle` → `--all`,
    `--nur-erlaubt` → `--allowed-only`, `--ohne-netz` → `--offline`, `--rueckspiel` → `--replay`, `--jetzt` → `--now`,
    `--archiv` → `--archive`, `--autor` → `--author`, `--blockieren` → `--block`, `--ruhe` → `--settle`,
    `--ausgabe-enthaelt/-regex/-gleich` → `--output-contains/-regex/-same`, `--ausgaben-merken` → `--keep-outputs`,
    `--absolut` → `--absolute`; commands `beobachtungen` → `observations`, `cache leeren` → `cache clear`.
  - States: green/amber/grey/red with the labels verified, stale, at-risk, unsupported, retracted, refuted.
  - Expiry classes: `never`, `files`, `ttl:…`, `until:…` (was `nie`, `dateien`, `bis:`).
  - Data format: English field names in objects and log entries (`claim`/`evidence`, `depends_on`, `record`/`check`/`retract`/
    `observation`/`attach`, …); `.underpin/config.json`, `.underpin/allow`, `.underpin/cache/outputs/`. Ledgers from 0.1 are not read;
    there were no outside users, so there is no migration path.
  - Environment variables: `UNDERPIN_AUTHOR`, `UNDERPIN_NOW`, `UNDERPIN_ARCHIVE`, `UNDERPIN_MCP_TRACE`.
  - Serve API: `/api/focus`, `/api/node`, `/api/timeline`, `/api/events`, `?group=author|source|topic`.
- Derivations are described as "no check of its own" instead of "not checked".
- `show` prints a readable summary (the object, the claim it backs, its events) instead of JSON; `--json` gives the raw object as
  before.

### Added (since 0.1.0)
- `underpin serve`: read-only web UI on 127.0.0.1 with a 3D overview, a 2D why view, sidebar, search, filters and a timeline
  that replays the log; live updates via server-sent events. Layout (ForceAtlas2 with a Barnes-Hut octree) runs in Rust.
- SessionStart hook: a short summary of refuted, stale and at-risk claims at the start of a Claude Code session.
- Warning when `claim --on` or `derive` builds on premises that are not green; `--strict` rejects instead.
- `audit --allowed-only`, `--offline`, `--strict` (exit 3 on a failed check); `hooks install-git [--block]`; `watch`.
- Output matching for command evidence (`--output-contains`, `--output-regex`, `--output-same`), with an opt-in output cache.
- `init --claude`: merges the project-local `.mcp.json` and `.claude/settings.json`; never touches the global configuration.
- Demo 2 (coding session) and demo 2b (scripted, no agent) with results.
- `cite` via MCP refuses loopback, link-local and unspecified addresses (literal, resolved or reached by a redirect).
- MCP instructions for the agent (both protocol eras): what to record, dated sources for time-bound values, `attach` checks only
  the exit code, `status` before building on a claim. Sharper descriptions of `cite`, `observations` and `attach`; the
  rejection of `attach --output-*` without a cache now names the `underpin run` command to use instead.
- SessionStart: one line when commands were observed but no claim was recorded yet.
- `underpin serve` explains an empty ledger (number of observed commands and how claims get in) instead of an empty scene.
- `underpin serve` sidebar in plain words: a summary sentence with the next command, root causes first (the propagation path
  folded), "Rests on" and "Depends on this" (with the number of dependent claims), one line per piece of evidence, relative
  times, folded history and raw object; header filters "Author" and "Arrange by". `/api/node` returns `evidence_info`,
  `root_causes` and `dependents` for this.
- Root causes in the sidebar are ordered by severity (refuted/retracted first, then stale); the summary says "further down"
  only for indirect causes.
- Everything in the repository is in English except recorded measurement data: the demo 2 example project is translated
  (`experiments/demo2-coding-session/project`, package `checkout`), as are the prompts of demo 1 and 2 (originals named by commit). The agents' recorded
  outputs stay as recorded (`experiments/demo1-research-aging/conclusions.json`, `experiments/demo1-research-aging/predicates.py`, the demo 2 claims in `experiments/demo2b-scripted/output.txt`), with
  explanations and translations in `experiments/demo1-research-aging/README.md` and `experiments/demo2-coding-session/claims.json`.
- README GIF of a timeline replay with a retraction cascade (`web/measure/readme-gif.mjs`, `web/measure/make-gif.py`).
- `underpin serve` names active filters in the bottom bar ("Filtered: 3 of 10 shown · Reset", state chips, author, time range)
  and shows a hint with a reset instead of an empty scene when the filters hide every node.
- UI tests in Chromium (`web/e2e`, `npm run e2e`, own CI job): timeline play/scrub/pause/step/live, filters and reset, a log
  entry arriving during playback, 2D/3D switches while playing, no console errors.
- SessionStart also shows the human one line (`systemMessage`), e.g. "underpin: 1 refuted, 2 at risk – run `underpin status`";
  the summary for the agent (`additionalContext`) reached the agent in a live test, but Claude Code does not show it.
- The Stop hook's message ends with "Reasons: underpin why #n"; README says when it appears (after each turn, not on `/exit`).
- New logo: a claim (green circle) resting on its evidence (a flat, split rhombus), replacing the knotted cords of the
  old name. Variants in `docs/images/logo/` (light, dark, auto, mono, tile, a 16-px drawing, lockups); header of the web
  UI and README, SVG favicon with a 32-px PNG fallback, social preview `docs/images/social-preview.png`.
- `THIRD-PARTY-NOTICES.md` for the JavaScript packages bundled into the web UI; `rust-version = "1.89"` in Cargo.toml.
- Repository layout for the release: the studies and demos are in `experiments/` (`phase1b-swebench`, `phase1c-swebench`,
  `demo1-research-aging`, `demo2-coding-session`, `demo2b-scripted`) with a one-page overview, `experiments/README.md`, that also
  explains the old name, the moved paths and the translations once; specifications, v0.2 results, the hook spike and the live test
  plan are in `docs/dev/`.
- The recorded demo 2 session is in the repository (`experiments/demo2-coding-session/session/`: the project with its ledger, and
  the transcript with local paths and request IDs replaced by placeholders), so the demo 2 evaluation and demo 2b re-run from a
  clone without tokens.
- A shorter README (the problem, quickstart, results in three bullets, limitations); the reference material moved to
  `docs/how-it-works.md` (model, Claude Code, web UI, FAQ, roadmap) and `docs/reference.md` (commands, evidence, expiry, exit
  codes, files, environment variables). The security model is in `SECURITY.md`.
- Recording a retracted claim or piece of evidence again still makes it count again, but the reply (CLI and MCP) now starts with a
  `WARNING` naming who retracted it, when and why, and the JSON carries `revives_retracted`.
- `--help` describes every option and argument of `derive`, `retract`, `attach`, `cite`, `run` and `graph`.
- CI checks the minimum supported Rust version (1.89) with `cargo check --locked`.

### Fixed
- `audit` now also re-checks failed file evidence whose files changed since the failure (a repair went unnoticed before).
- In the 3D view the sidebar was pushed off-screen after a selection.
- `underpin serve`: a narrowed time range ("Recorded in") stayed active, unseen, through the timeline and back to live and hid
  every node recorded after it; "Live" now resets it.
- `underpin serve`: the author filter switched to another author when a new author appeared (it kept a position in the sorted list,
  not the name).
- `underpin serve`: the 3D camera and node size were fitted to the graph as it was at page load. A live ledger that grew from empty or
  from a few nodes ended up outside the picture, and the overview (Home) did not bring it back. They are now fitted again each time
  the node count doubles (the camera only flies if the user has not moved it since), and the overview fits the current graph.
- `audit` (and with it `watch` and the git hook), `run` and `cite` no longer hold the write lock while commands and fetches run,
  so the agent's PostToolUse hook no longer waits for a long test run. They read and plan under the lock and append the results
  under a short one; entries outside a replay ledger carry the time of writing, so the log stays in time order.
- `web/dist` no longer depends on the previous build: Tailwind also scanned `dist/` and the test scripts for class names.
- A retraction applies to what was recorded before it. Recording the same evidence again (same content, so the same hash) after
  its retraction left it retracted for good; it now counts again, in `status`, `why`, `audit`, the cascade and the serve timeline.
  The same holds for a claim recorded again.
- The address guard of `cite` via MCP could be bypassed by an HTTP redirect: ureq followed redirects itself and only the first
  URL was checked. underpin now follows redirects by hand (at most 5) and checks every hop (scheme and address); names are
  checked against the addresses they resolve to. `audit` applies the same guard to sources recorded via MCP.
- Expiry strings: a multibyte character (`--expiry 'ttl:5é'`) made underpin panic; a huge TTL overflowed; impossible dates such as
  `until:2026-02-31` and times such as `T24:00:00Z` were accepted. All are now rejected with "invalid expiry" (negative TTLs too).
- The MCP server no longer ends when a request panics: the request gets a JSON-RPC error (-32603), later requests are answered.
- `cite --quote ' '` (empty or whitespace only) made any page green, since every text contains the empty string; so did an
  `--output-regex` that matches the empty string (`''`, `.*`, `^`). Both are rejected now (CLI and MCP), and such evidence recorded
  earlier fails its next check. Empty `--output-contains` was already rejected.
- An unreadable directory or a broken symlink anywhere in the project made all file evidence stale, and `audit` ended with an
  error. Only the listed files matter now: paths that match no pattern are never read, unreadable directories are skipped, a
  listed file that cannot be read counts as changed (and is rejected when recording).
- `hooks install-git --block` fails closed: it also stops the commit when the audit could not run (exit 1) or underpin is not
  found, and says that `git commit --no-verify` skips the check. Before, exit 1 let the commit through. The exit codes of `audit`
  (0 ran, 1 could not run, 3 a check failed with `--strict`) are documented in the hook and in `docs/reference.md`.
- An incomplete last line in `log.jsonl` (a crash during a write) made the whole ledger unreadable. It is now ignored with a
  warning, `fsck` reports it, and the next write moves it to `.underpin/log.incomplete` and starts on a clean line. A complete last
  line without its newline is kept and the newline added.
- MCP `attach` turned `"exit": 1.0` (a JSON number with a fraction part, as some clients send integers) into exit 0 without a word.
  Integer-valued numbers now map to their code; anything else (`1.5`, `true`, out of range) is an error. `limit` of `observations`
  and `buckets` of `cite` are checked the same way instead of being dropped.
- `audit` (and `watch`, the git hook) re-ran commands without a time limit, so one hanging command stopped everything. Commands
  now run with a timeout (`--timeout`, default 120s, also `UNDERPIN_AUDIT_TIMEOUT`; `0s` for none) in their own process group,
  which is killed when the time is up; Ctrl+C is passed on to it. A timed-out check is "could not run" and not counted, not
  refuted; with `--strict` the audit then exits 1.
- Attached commands (`attach`) are re-run the way Claude Code ran them: in `bash -c` instead of `sh -c` (dash on Debian and Ubuntu
  broke `source`, `[[ ]]` and the like), and with stdout and stderr captured as one stream. Claude Code reports a Bash call to
  the hook that way, with the output trimmed (seen in the recorded demo 2 session, Claude Code 2.1.310), so `--output-same` on
  attached evidence failed its first audit. The re-run is now compared with and without surrounding whitespace. The shell and
  the capture are stored with the evidence (`argv`, `merged_output`); evidence attached before keeps `sh -c`. `run` executes argv
  directly, without a shell, as before.
- An empty or whitespace-only claim text is rejected (CLI and MCP) instead of recorded.
- `log` printed the channel as `Cli`/`Mcp`/`Hook`; it is lowercase now, as everywhere else.
- The test `watch_checks_after_file_change` could fail (1 in 8 runs): it waited for the claim to turn red, which happens just
  before `watch` prints its report. It now waits for the report.
- The UI tests (`web/e2e`) hung with `underpin serve` still running when the browser failed to launch; setup failures now stop
  both and fail the test.

## [0.1.0] – 2026-10-24

Under the old name quipu.

Local release, not published.

- Append-only, content-addressed ledger (`.quipu/objects`, hash-chained `.quipu/log.jsonl`), file lock, `fsck`.
- Claims with premises; evidence of three kinds (command with expected exit, source with extractor, derivation), each with an expiry.
- States from fixed rules with retraction cascade, evaluated by hand and checked against the `ascent` Datalog engine (property test).
- `audit` with allowlist, confirmation and dry run; replay mode with an archive and a set clock; `why`.
- MCP server (both protocol eras), Claude Code hook for observing Bash commands, `attach`.
- `graph --dot` and a self-contained `graph --html`.
- Demo 1 (preregistered replay over 12 weeks of GitHub history): partial success.
