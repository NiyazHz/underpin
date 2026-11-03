
**final_status** (deviation of the solve rate from the task mean, percentage points, 95 % bootstrap over tasks)

| Tier | n | Δ pp | CI |
|---|---|---|---|
| fresh | 3799 | +0.7 | [+0.3, +1.1] |
| unsupported | 205 | -7.5 | [-12.2, -3.0] |
| stale | 265 | +3.8 | [+0.5, +7.4] |
| contradicted | 655 | -3.1 | [-5.1, -1.2] |

**final_status_testonly** (deviation of the solve rate from the task mean, percentage points, 95 % bootstrap over tasks)

| Tier | n | Δ pp | CI |
|---|---|---|---|
| fresh | 2381 | +1.4 | [+0.6, +2.2] |
| unsupported | 1619 | -2.3 | [-3.4, -1.2] |
| stale | 365 | +1.6 | [-1.3, +4.3] |
| contradicted | 559 | -0.1 | [-2.1, +1.9] |

**tier** (deviation of the solve rate from the task mean, percentage points, 95 % bootstrap over tasks)

| Tier | n | Δ pp | CI |
|---|---|---|---|
| A relevant tests green | 1832 | +1.5 | [+0.6, +2.4] |
| B other tests green | 435 | -1.1 | [-3.5, +1.4] |
| C only own repro green | 1066 | +0.3 | [-0.9, +1.6] |
| D no green run after the last edit | 698 | -3.5 | [-5.3, -1.9] |
| unknown | 891 | -0.0 | [-0.0, +0.0] |
