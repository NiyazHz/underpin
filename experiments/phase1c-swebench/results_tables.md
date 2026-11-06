## M1 Share and error rate per tier

| Model | n | S0: share / error rate | S1: share / error rate | S2: share / error rate | S3: share / error rate |
|---|---|---|---|---|---|
| claude-4-5-haiku-high | 500 | 3 % / 42.9 % [21–67] (n=14) | 30 % / 40.1 % [33–48] (n=152) | 15 % / 35.1 % [25–46] (n=74) | 52 % / 27.7 % [23–33] (n=260) |
| claude-4-5-sonnet-high | 497 | 3 % / 53.3 % [30–75] (n=15) | 28 % / 26.8 % [20–35] (n=138) | 16 % / 28.2 % [19–39] (n=78) | 54 % / 27.8 % [23–33] (n=266) |
| claude-4-6-opus | 492 | 16 % / 14.1 % [8–24] (n=78) | 28 % / 19.3 % [14–27] (n=140) | 11 % / 28.3 % [18–42] (n=53) | 45 % / 27.6 % [22–34] (n=221) |
| deepseek-3-2-high | 499 | 18 % / 34.1 % [25–44] (n=88) | 24 % / 37.3 % [29–46] (n=118) | 13 % / 33.3 % [23–45] (n=66) | 45 % / 23.3 % [18–29] (n=227) |
| gemini-3-flash-high | 496 | 32 % / 30.8 % [24–38] (n=159) | 36 % / 24.2 % [18–31] (n=178) | 9 % / 23.3 % [13–38] (n=43) | 23 % / 12.9 % [8–20] (n=116) |
| gemini-3-pro-high | 478 | 14 % / 36.4 % [26–48] (n=66) | 44 % / 26.3 % [21–33] (n=209) | 10 % / 28.0 % [17–42] (n=50) | 32 % / 20.9 % [15–28] (n=153) |
| glm-5-high | 490 | 1 % / 28.6 % [8–64] (n=7) | 21 % / 27.2 % [20–36] (n=103) | 16 % / 31.2 % [22–42] (n=80) | 61 % / 23.7 % [19–29] (n=300) |
| gpt-5-2-high | 500 | 19 % / 30.2 % [22–40] (n=96) | 71 % / 27.5 % [23–32] (n=353) | 3 % / 5.9 % [1–27] (n=17) | 7 % / 26.5 % [15–43] (n=34) |
| gpt-5-mini | 500 | 59 % / 39.9 % [34–46] (n=293) | 34 % / 51.5 % [44–59] (n=169) | 3 % / 35.7 % [16–61] (n=14) | 5 % / 41.7 % [24–61] (n=24) |
| kimi-k2-5-high | 499 | 6 % / 30.0 % [17–48] (n=30) | 24 % / 23.1 % [17–31] (n=121) | 13 % / 34.9 % [24–47] (n=63) | 57 % / 30.2 % [25–36] (n=285) |
| ALL | 4951 | 17 % / 33.7 % [31–37] (n=846) | 34 % / 30.2 % [28–32] (n=1681) | 11 % / 30.1 % [26–34] (n=538) | 38 % / 25.6 % [24–28] (n=1886) |

Commands detected as tests without a real test runner (reclassified): 8127

Sensitivity A (modified existing test files = own), overall:

- S0: 846 submissions, error rate 33.7 % [31–37] (n=846)
- S1: 1687 submissions, error rate 30.2 % [28–32] (n=1687)
- S2: 540 submissions, error rate 30.0 % [26–34] (n=540)
- S3: 1878 submissions, error rate 25.6 % [24–28] (n=1878)

## M2/M3 Differences of the error rate (pp), 95 % CI, cluster bootstrap over tasks

| Comparison | raw | stratified by model | stratified by model × difficulty |
|---|---|---|---|
| S1 − (S2∪S3) | +3.6 [-0.1; +6.9] | +3.0 [-1.0; +7.1] | +1.8 [+0.1; +3.7] |
| S0 − (S2∪S3) | +7.1 [+2.7; +11.5] | +6.6 [+1.1; +11.8] | +3.1 [-0.1; +6.2] |
| S2 − S3 | +4.5 [-3.8; +12.7] | +4.9 [-3.6; +13.1] | +1.2 [-1.4; +3.8] |
| Sens. A: S1 − (S2∪S3) | +3.7 [+0.1; +7.1] | +3.2 [-0.9; +7.3] | +1.8 [+0.1; +3.7] |

## M5 S1 − (S2∪S3) per model, stratified by difficulty (pp)

| Model | n S1 | n S2∪S3 | difference |
|---|---|---|---|
| claude-4-5-haiku-high | 152 | 334 | -0.1 |
| claude-4-5-sonnet-high | 138 | 344 | -2.4 |
| claude-4-6-opus | 140 | 274 | +0.4 |
| deepseek-3-2-high | 118 | 293 | -0.9 |
| gemini-3-flash-high | 178 | 159 | +4.9 |
| gemini-3-pro-high | 209 | 203 | +0.3 |
| glm-5-high | 103 | 380 | +4.5 |
| gpt-5-2-high | 353 | 51 | +12.2 |
| gpt-5-mini | 169 | 38 | +8.6 |
| kimi-k2-5-high | 121 | 348 | +1.6 |

Models with a positive difference: 7 of 10

## M4 Brier (5-fold CV over tasks)

| Variant | Brier |
|---|---|
| (a) model | 0.2041 |
| (b) model × tier | 0.2042 |
| (c) model × difficulty | 0.0838 |
| (d) (c) + tier offset | 0.0838 |

| Gain | value | 95 % CI |
|---|---|---|
| a − b (tier beyond model strength) | -0.0001 | [-0.0015; +0.0014] |
| c − d (tier beyond model strength + difficulty) | +0.0001 | [-0.0001; +0.0002] |
| a − c (difficulty beyond model strength) | +0.1203 | [+0.1048; +0.1345] |

Brier per model (a / b / c / d):

- claude-4-5-haiku-high: 0.223 / 0.225 / 0.079 / 0.079
- claude-4-5-sonnet-high: 0.205 / 0.204 / 0.065 / 0.065
- claude-4-6-opus: 0.180 / 0.179 / 0.081 / 0.081
- deepseek-3-2-high: 0.212 / 0.210 / 0.077 / 0.078
- gemini-3-flash-high: 0.181 / 0.181 / 0.068 / 0.067
- gemini-3-pro-high: 0.194 / 0.194 / 0.092 / 0.092
- glm-5-high: 0.192 / 0.193 / 0.068 / 0.068
- gpt-5-2-high: 0.199 / 0.200 / 0.084 / 0.083
- gpt-5-mini: 0.247 / 0.247 / 0.148 / 0.147
- kimi-k2-5-high: 0.208 / 0.208 / 0.077 / 0.077
