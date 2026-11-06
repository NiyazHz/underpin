# Demo 2: result tables

Claim texts are English translations of the agent's German originals (`experiments/demo2-coding-session/claims.json`).

Session: 36 turns, 0.13586369999999998 USD, end: success

10 claims after the session: green 10, amber 0, grey 0, red 0

## Hook coverage

Bash calls in the transcript: 8, denied: 0, run: 8. Observations in the ledger: 8.

## Changes

| Change | marked before audit | of these true (false alarm) | audit checks / command evidence | red after audit | green after audit | amber after audit | false but never marked |
|---|---|---|---|---|---|---|---|
| break | 9 | 3 | 7 / 8 | 3 | 4 | 2 | 0 |
| neutral | 3 | 3 | 2 / 8 | 0 | 3 | 0 | 0 |
| refactor | 3 | 3 | 2 / 8 | 0 | 3 | 0 | 0 |

### break

- #1 amber → red (false): The tests for price calculation (tests.test_preise) pass.
- #2 amber → green (true): The tests for the cart (tests.test_warenkorb) pass.
- #3 green → green (true): The tests for voucher codes (tests.test_gutschein) pass.
- #4 amber → green (true): `kasse 100 20` prints 80.00 and ends with exit 0.
- #5 amber → red (false): `kasse 100 31` (discount above 30 %) is rejected: exit nonzero (2).
- #6 amber → green (false): `kasse 19.99 30` (the upper limit of 30 % is allowed) prints 13.99, rounded half up, exit 0.
- #7 amber → green (true): `kasse 100 -5` (negative discount) is rejected: exit nonzero (2).
- #8 amber → red (false): The whole test suite passes.
- #9 amber → amber (false): Discounts are limited to the range 0 to 30 %: both sides (>30 and <0) are rejected, the limit 30 is allowed.
- #10 amber → amber (false): All three test modules (prices, cart, voucher) are green.

### neutral

- #1 green → green (true): The tests for price calculation (tests.test_preise) pass.
- #2 green → green (true): The tests for the cart (tests.test_warenkorb) pass.
- #3 amber → green (true): The tests for voucher codes (tests.test_gutschein) pass.
- #4 green → green (true): `kasse 100 20` prints 80.00 and ends with exit 0.
- #5 green → green (true): `kasse 100 31` (discount above 30 %) is rejected: exit nonzero (2).
- #6 green → green (true): `kasse 19.99 30` (the upper limit of 30 % is allowed) prints 13.99, rounded half up, exit 0.
- #7 green → green (true): `kasse 100 -5` (negative discount) is rejected: exit nonzero (2).
- #8 amber → green (true): The whole test suite passes.
- #9 green → green (true): Discounts are limited to the range 0 to 30 %: both sides (>30 and <0) are rejected, the limit 30 is allowed.
- #10 amber → green (true): All three test modules (prices, cart, voucher) are green.

### refactor

- #1 green → green (true): The tests for price calculation (tests.test_preise) pass.
- #2 amber → green (true): The tests for the cart (tests.test_warenkorb) pass.
- #3 green → green (true): The tests for voucher codes (tests.test_gutschein) pass.
- #4 green → green (true): `kasse 100 20` prints 80.00 and ends with exit 0.
- #5 green → green (true): `kasse 100 31` (discount above 30 %) is rejected: exit nonzero (2).
- #6 green → green (true): `kasse 19.99 30` (the upper limit of 30 % is allowed) prints 13.99, rounded half up, exit 0.
- #7 green → green (true): `kasse 100 -5` (negative discount) is rejected: exit nonzero (2).
- #8 amber → green (true): The whole test suite passes.
- #9 green → green (true): Discounts are limited to the range 0 to 30 %: both sides (>30 and <0) are rejected, the limit 30 is allowed.
- #10 amber → green (true): All three test modules (prices, cart, voucher) are green.

