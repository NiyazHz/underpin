This project was called quipu until 2026-11-06; commands here use the old name.

# quipu v0.2a – Specification: `quipu serve` (web UI)

As of 2026-10-25. Commissioned by the author. Deviations during the build are documented at the end under
"Deviations" and in the commit. Order afterwards: v0.2b (measurement improvements, preregistered),
then review and publication.

> Translated from German for v0.2.0. API paths, parameters and file names are given in their current English form;
> the content is unchanged. The German original is in the git history.

## 1 Goal

The author uses quipu on their own notebook. `quipu serve` shows the ledger in the browser:
3D overview, 2D working view, sidebar, search/filters, timeline. The architecture is common practice:
layout in the Rust server, the browser only draws, assets embedded in the binary. Design and interaction are designed
specifically for quipu (evidence, cascade, timeline). ForceAtlas2 and Barnes-Hut are implemented after the publications
(Jacomy et al. 2014; Barnes & Hut 1986).

**Non-goals:** writing from the UI, triggering `audit` or commands, multi-user operation, access
from other machines, WASM layout.

## 2 Backend

- `quipu serve [--port N]`, default port 7878, `--port 0` picks a free port. Binds **only to 127.0.0.1**.
  There is no option for another address.
- Rust, axum + tokio. A module of its own, `src/serve/`. The MCP server and the CLI stay synchronous.
- **Strictly read-only:**
  - only GET/HEAD, everything else returns 405;
  - no call of `audit`, `run` or `check::command`, no network fetch;
  - nothing is written to `.quipu/` or to the project.
  - It reads the log, the objects and, as `status` does, the files behind file evidence (for their hashes).
- **JSON API:**

  | Path | Content |
  |---|---|
  | `/api/graph?group=author\|source\|topic` | nodes, edges, colors, levels, 3D positions |
  | `/api/focus?id=…&depth=k` | subgraph around a node (premises and conclusions) with a 2D layered layout |
  | `/api/node?id=…` | claim or evidence, state, reasons, evidence, why tree, history |
  | `/api/log?from=n` | log lines from index n |
  | `/api/timeline` | color changes per log step |
  | `/api/events` | SSE: `snapshot` whenever the log changes, and a tick every minute for time-based expiry |

- The states come from the same functions as `status`, `why` and `show` (`ops`, `eval`, `expiry`).
  The ledger is only reloaded when the length or modification time of the log changes.
- **Security:**
  - The Host header must be `127.0.0.1:PORT`, `localhost:PORT` or `[::1]:PORT`, otherwise 403. This protects against DNS rebinding.
  - No CORS headers.
  - A strict Content Security Policy without inline scripts, `frame-ancestors 'none'`, `nosniff`, `no-referrer`.
  - User text is only rendered as text: no `innerHTML`, no `dangerouslySetInnerHTML`.

## 3 Layout (Rust, server side)

- **Nodes:**
  - claims and evidence.
  - Evidence and sources are on level 0.
  - For claims: level = 1 + the highest level of their premises. Conclusions are therefore on top.
- **Edges:** evidence → claim and premise → conclusion.
- **3D:**
  - z = level, fixed.
  - x/y after ForceAtlas2: linear attraction along the edges, repulsion (degree+1)(degree+1)/d via a Barnes-Hut octree.
  - Anchor springs pull towards the group center. Groups are agent (author), source (host or command) or topic.
  - Forces are computed in parallel with `std::thread::scope`, without an additional crate.
- **Stability:**
  - Start positions are deterministic from the hashes.
  - The positions are cached in the server's memory. With new records, known nodes start at their old position and new ones at the centroid of their neighbors. Few iterations and a spring to the old position keep the movement small.
  - No disk cache, because the server is strictly read-only.
- **2D (focus):**
  - Layers by level, order by the barycenter heuristic (a few sweeps up and down).
  - Meant for subgraphs around one node, so why paths stay readable.

## 4 Frontend

- Vite + React + TypeScript + three.js via @react-three/fiber, controls after shadcn/ui (Tailwind, Radix).
- Nodes are drawn by instancing, edges as one `LineSegments` object.
- The built `web/dist/` is embedded into the binary with rust-embed. No Node is needed at runtime.
- `web/dist/` is **checked in**, so that `cargo install --path .` works on the notebook without Node.
  It is rebuilt with `web/build.sh`.
- npm:
  - lockfile, exact versions, `ignore-scripts=true` in `web/.npmrc`.
  - Installed with `--before` set to a date at least two weeks back, against freshly published packages.
- **Size:** frontend source under about 1,500 lines, no file over 400 lines.

**Views and features**
1. **3D overview:** green/amber/red/grey, evidence smaller. Edges into the cascade, i.e. to amber or red nodes, are highlighted.
2. **2D working view:** layered layout of the focus subgraph with labels, why path highlighted.
3. **Sidebar:** claim, state, reasons, evidence, why tree, history (log lines of the object).
4. **Search and filters:** search over text and `#n`, filters by state, agent and time range.
5. **Timeline:** the log can be played back, with start/pause, slider and speed.
   - Nodes appear when they are recorded.
   - Color changes run as a wave by level. Retraction and cascade become visible this way.
   - The server computes the colors per step from the log prefix, with the time of the line as "now".
   - File expiry cannot be reconstructed historically and is not shown in the timeline. The UI says so.
6. **Navigation:**
   - click selects, double click focuses.
   - "Jump to premise" and "jump to conclusion" in the sidebar.
   - Keyboard: `/` search, `Esc` deselect.

## 5 Acceptance

**Pilot (first, result reported):**
- Synthetic ledger with 10,000 nodes, self-generated with `examples/synth_ledger.rs`.
- **Layout:** 3D layout in Rust under 1 s (release build, this machine with 4 cores), measured as the median of 5 runs.
- **Drawing:** about 60 fps while rotating, measured headless with Playwright/Chromium via `requestAnimationFrame` (median over 5 s).
  - If Chromium runs without a real GPU (SwiftShader), the value is only a lower bound. The real fps stay **unchecked** until the author reads them on the notebook with the built-in fps display (`?fps=1`).

**Tests (Rust, integration against the running server):**
- **Network:** listens on 127.0.0.1 only. A wrong Host header gives 403, `localhost` and `127.0.0.1` are accepted.
- **Methods:** POST, PUT and DELETE give 405 or 404 on all paths.
- **Read-only:** the log and `.quipu/` are unchanged after calling all endpoints (checksum).
- **Escaping:** text like `<script>`/`<img onerror>` arrives as a JSON string. Static responses carry the CSP. The sources contain no `innerHTML` and no `dangerouslySetInnerHTML`.
  - Plus a Playwright test if possible: such a claim is displayed as text and no script runs.
- **SSE:** after `quipu claim` a `snapshot` event arrives within 2 s.
- **Paths:** path traversal on the embedded assets returns nothing outside `dist/`.

**Whatever needs a real browser with a GPU remains unchecked.** The results mark it as such.

## 6 Tools

- **Node.js v24.22.1 LTS:**
  - the official tarball from nodejs.org into `~/.local/node-v24.22.1`, verified against SHASUMS256;
  - only for building;
  - no global npm in system paths.
- **Playwright with Chromium:** as a dev dependency in `web/`. The browser goes to `~/.cache/ms-playwright`, about 150–200 MB. Only for measurements and the escaping test.
- **Rust crates:** axum, tokio, rust-embed, mime_guess (for the content type).
- Further new tools are announced first.

## 7 Afterwards

- README section "UI" with building (`web/build.sh`, optional) and starting (`quipu serve`, browser at `http://127.0.0.1:7878`).
- A report after the pilot and after every milestone.

## Deviations

1. **Nodes as instanced billboards instead of instanced sphere meshes:**
   - 4 instead of 60 vertices per node; the sphere is shaded in the shader.
   - Picking by screen projection instead of a raycast.
   - Reason: with SwiftShader the nodes were the largest cost.
2. **Layout calibrated:**
   - 100 iterations cold, 40 warm.
   - θ = 1.5, group anchor 0.05, spring to the old position 2.0.
   - Group centers on a circle with radius 4·√n, stack height a third of the width.
3. **2D:** evidence sits directly below its claim instead of on level 0. The focus subgraph contains the evidence of all included claims.
4. **Incremental timeline:**
   - The rules of `eval::evaluate` are rebuilt index-based for it.
   - A test makes sure both give the same colors after every step.
5. **Generator as a library module:** `serve::synth`, so tests can use it.
   - Chains reach up to level 6.
   - 85 % of the premises come from the same agent.
   - 10 % of the sources have `ttl:2h`.
6. **Playwright:**
   - Chromium needed 21 missing Debian packages including a font. They were unpacked user-locally, with approval (option A); list and removal in `web/measure/LIBS.md`.
   - The browser download was 278 MB, larger than the announced 150–200 MB.
7. **fps goal not demonstrated:** measured only with SwiftShader (lower bound). The diagnostic parameters `?aa0`, `?e0` (originally `?k0`) and `?n0` were added.
8. **Graph JSON:** additionally carries the record time per node, for the label of the time range filter.

Results: `docs/dev/RESULTS-v0.2a.md`.
