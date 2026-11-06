#!/bin/sh
# Builds the small example ledger of the README GIF in the current (empty) directory: a currency converter with the
# ECB rates of 2026-11-03 (fetched from api.frankfurter.dev), a replay ledger with a set clock, and one retraction.
# Then: underpin --now 2026-11-03T15:00:00Z serve --port 7892 (fixed clock: the relative times stay the same), and in web/:
#   ZOOM=6 PAN=90 DEPTH=1 ZOOM2=3 OVERVIEW=5,60,-50 measure/with-libs.sh node measure/readme-gif.mjs http://127.0.0.1:7892/ '#7' measure/results/gif dark
#   uv run --no-project --with pillow python -I measure/make-gif.py measure/results/gif ../docs/images/replay.gif
set -eu
Q=${UNDERPIN:-underpin}
cat > fx.sh <<'SH'
#!/bin/sh
# fx.sh AMOUNT FROM TO: converts with the ECB rates of 2026-11-03 (rates-2026-11-03.txt)
LC_ALL=C awk -v a="$1" -v to="$3" '$1 == to { printf "%.2f %s\n", a * $2, to }' rates-2026-11-03.txt
SH
printf 'USD 1.1179\nJPY 176.95\n' > rates-2026-11-03.txt
cat > test.sh <<'SH'
#!/bin/sh
set -e
[ "$(sh fx.sh 1 EUR USD)" = "1.12 USD" ]
[ "$(sh fx.sh 10 EUR JPY)" = "1769.50 JPY" ]
echo ok
SH
t() { export UNDERPIN_NOW="2026-11-03T$1:00Z"; }
export UNDERPIN_AUTHOR=agent
$Q init --replay >/dev/null
U="https://api.frankfurter.dev/v1/2026-11-03?symbols=USD,JPY"
t 14:02; $Q claim "ECB reference rate on 2026-11-03: 1 EUR = 1.1179 USD" --topic rates
t 14:03; $Q cite '#1' "$U" --json-path .rates.USD --expiry never
t 14:04; $Q claim "ECB reference rate on 2026-11-03: 1 EUR = 176.95 JPY" --topic rates
t 14:05; $Q cite '#3' "$U" --json-path .rates.JPY --expiry never
t 14:07; $Q claim "fx.sh rounds to two decimals" --topic code
t 14:08; $Q run '#5' --files fx.sh,test.sh -- sh test.sh
t 14:10; $Q claim "fx.sh 100 EUR USD prints 111.79 USD" --on '#1' --on '#5' --topic code
t 14:11; $Q run '#7' --files fx.sh,rates-2026-11-03.txt --output-contains "111.79 USD" -- sh fx.sh 100 EUR USD
t 14:12; $Q claim "fx.sh 100 EUR JPY prints 17695.00 JPY" --on '#3' --on '#5' --topic code
t 14:13; $Q run '#9' --files fx.sh,rates-2026-11-03.txt --output-contains "17695.00 JPY" -- sh fx.sh 100 EUR JPY
t 14:15; $Q claim "The README example (100 EUR in USD and JPY) is correct" --on '#7' --on '#9' --topic docs
t 14:16; $Q derive '#11' --rule "the example shows exactly these two outputs"
t 14:18; $Q claim "Release 0.3 can ship" --on '#11' --on '#5' --topic release
t 14:19; $Q derive '#13' --rule "docs correct and tests green"
export UNDERPIN_AUTHOR=reviewer
t 14:31; $Q retract '#1' --reason "rate was read from /latest in the session, not from the 2026-11-03 source"
