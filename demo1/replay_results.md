# Demo 1 replay: result tables

t0 = 2026-07-31T00:00:00Z, 80 repos, 381 base facts, 120 conclusions

Conclusions true at t0 according to their predicate: 120 of 120 (false ones are not counted as 'flipped')

## K1 Share of changed base facts (against t0, reconstructible only)

| Timepoint | release | commit | stars | license | archived | release+commit |
|---|---|---|---|---|---|---|
| 2026-08-14 | 39/65 | 65/78 | – | 0/73 | – | 73 % |
| 2026-08-28 | 45/65 | 67/78 | – | 0/73 | – | 78 % |
| 2026-09-25 | 51/65 | 73/78 | – | 0/73 | – | 87 % |
| 2026-10-23 | 57/65 | 74/78 | – | 0/73 | – | 92 % |

## K2/K3 Cascade against the comparison methods

Scored: conclusions that are true at t0 and only read reconstructible facts. Flipped: true at t0, false at t.

| Timepoint | scored | flipped | K2 all (Wilson) | K2 complete | false alarms V2 | V1 | V1b | V1c recall | V1c false alarms | audit checks |
|---|---|---|---|---|---|---|---|---|---|---|
| 2026-08-14 | 82 | 14 | 14/14 [0.78–1.00] | 14/14 | 37 | 68 | 68 | 12/14 | 55 | 223 |
| 2026-08-28 | 82 | 15 | 15/15 [0.80–1.00] | 15/15 | 42 | 67 | 67 | 12/15 | 57 | 223 |
| 2026-09-25 | 82 | 20 | 20/20 [0.84–1.00] | 20/20 | 40 | 62 | 62 | 19/20 | 53 | 381 |
| 2026-10-23 | 82 | 18 | 18/18 [0.82–1.00] | 18/18 | 43 | 64 | 64 | 18/18 | 55 | 223 |

K2 (all) at the main timepoint 2026-09-25: cluster bootstrap over repos, 95 % CI [1.00–1.00]

## K4 Completeness of the premises

118 of 120 conclusions (98 %) name all facts their predicate reads.

Incomplete: F66, F111

## K5 Checking effort

Re-collection: 240 URLs per timepoint; audit see column above.
