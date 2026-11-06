This project was called quipu until 2026-11-06; commands here use the old name.

# quipu v0.2a – Results: `quipu serve`

As of 2026-10-25. Spec: `docs/dev/SPEC-v0.2a.md`. Measured on the development server (Intel Pentium Silver J5040, 4 cores,
Debian 12, no GPU access for the user).

> Translated from German for v0.2.0; numbers unchanged. Script names are the current ones
> (`examples/synth_ledger.rs`, `examples/layout_bench.rs`, `web/measure/views.mjs`).

## Pilot: 10,000 nodes

Synthetic replay ledger from `examples/synth_ledger.rs`:
- 5,000 claims and 5,000 pieces of evidence, 10,971 edges, 12,051 log lines.
- 5 agents, chains up to level 6.
- Measured with `examples/layout_bench.rs`.

| Measurement | Result | Goal |
|---|---|---|
| 3D layout cold (100 iterations), median of 5 runs | **0.56 s** | < 1 s ✓ |
| Warm start (40 iterations), same graph | 0.23 s; movement median 0.4 %, p95 0.9 %, max 2.5 % of the width | little movement ✓ |
| Load ledger / graph model | 0.26 s / 0.02 s | – |
| Colors (states of all nodes) | 0.04 s | – |
| Timeline, 1,500 steps | 0.024 s (naive version before: 21 s) | – |
| Graph JSON | 2.1 MB | – |

The first version needed 7.6 s for the layout. What made it faster:
- Empty octree cells are no longer visited.
- New nodes start topologically at the centroid of their premises.
- 100 instead of 200 iterations.

**fps in the browser.** Measured with Playwright/Chromium headless, software rendering (SwiftShader), 1600×900, the scene rotates
continuously (`?fps=1`), median over 6–10 s:

| Ledger | everything | without anti-aliasing | nodes only | edges only | empty scene |
|---|---|---|---|---|---|
| synthetic, 10,000 nodes | 2.8 | 4.4 | 5.2 | 17.6 | 60 |
| demo 1, 1,002 nodes | 21 | 29 | 33 | 60 | 60 |

**The goal "about 60 fps with 10,000 nodes" is not demonstrated.**
- The values are only a lower bound: the CPU rasterizes every frame itself.
- Without geometry the same environment reaches 60 fps. The cost lies entirely in software rasterization.
- On a real GPU, 10,000 instanced quads and 11,000 lines are little work, but that is **not** measured.
- The author checks on the notebook with `http://127.0.0.1:7878/?fps=1`. For diagnosis, `&aa0`, `&e0` and `&n0` switch off anti-aliasing, edges and nodes.

## Tests

- **Rust (`tests/serve.rs`, 7 tests, green):**
  - listens on 127.0.0.1 only;
  - Host header: 403 for foreign hosts, a different port and without a port;
  - POST, PUT, DELETE and PATCH give 405 everywhere;
  - ledger and project stay byte-identical after calling all endpoints;
  - HTML in a claim's text arrives unchanged as a JSON string, with `nosniff`;
  - CSP without inline scripts, path traversal returns nothing;
  - SSE reports a new record in under 2 s;
  - the sources contain no `innerHTML` and no `dangerouslySetInnerHTML`.
- **Timeline (unit test):** the incremental timeline gives the same colors as the full evaluation after every step, including time-based expiry.
- **Browser (`web/measure/views.mjs`):** screenshots of all views, light and dark, with three ledgers:
  - synthetic;
  - demo 1 (replay);
  - demo 2 (after the break).
  - Via the Rust server with an active CSP: no console or CSP errors, no dialog opened.

## Design after the screenshots

The screenshots showed five defects, all fixed:
- Conclusions stood as a tower in the middle. The cause was the synthetic generator: the groups were too close together.
- The edges covered everything. They are now translucent and only carry color in cascades.
- Dimmed nodes turned black on a light background. Now they fade towards the background.
- In 2D all evidence was at the bottom. Now it sits directly below its claim.
- During playback the sidebar showed today's description next to the historical color. Now it says "then" and "now".

## Unchecked

- fps on a real GPU (see above).
- Mouse and touch interaction over a longer time, e.g. the feel of rotation and zoom.
- Behavior with ledgers well above 10,000 nodes.
- `cargo install --path .` on the notebook.
