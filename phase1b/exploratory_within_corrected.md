Corrected version (after phase 1c, real test runners). Original version: exploratory_within.md


**final_status** (deviation of the solve rate from the task mean, percentage points, 95 % bootstrap over tasks)

| Tier | n | Δ pp | CI |
|---|---|---|---|
| fresh | 3744 | +0.6 | [+0.2, +1.1] |
| unsupported | 221 | -7.3 | [-11.5, -3.0] |
| stale | 271 | +3.8 | [+0.6, +7.4] |
| contradicted | 688 | -2.5 | [-4.6, -0.6] |

**final_status_testonly** (deviation of the solve rate from the task mean, percentage points, 95 % bootstrap over tasks)

| Tier | n | Δ pp | CI |
|---|---|---|---|
| fresh | 2156 | +1.4 | [+0.6, +2.4] |
| unsupported | 1840 | -2.1 | [-3.0, -1.2] |
| stale | 301 | +1.5 | [-1.5, +4.5] |
| contradicted | 627 | +0.4 | [-1.4, +2.1] |

**tier** (deviation of the solve rate from the task mean, percentage points, 95 % bootstrap over tasks)

| Tier | n | Δ pp | CI |
|---|---|---|---|
| A relevant tests green | 1780 | +1.5 | [+0.7, +2.4] |
| B other tests green | 284 | -0.3 | [-3.6, +2.7] |
| C only own repro green | 1224 | +0.1 | [-1.0, +1.3] |
| D no green run after the last edit | 743 | -3.6 | [-5.4, -2.0] |
| unknown | 891 | -0.0 | [-0.0, +0.0] |
