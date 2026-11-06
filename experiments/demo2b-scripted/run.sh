#!/bin/sh
# Demo 2b (v0.2b): underpin speaks up by itself. No agent and no tokens, on a copy of the demo 2 ledger.
# Spec: docs/dev/SPEC-v0.2b.md. Results: experiments/demo2b-scripted/RESULTS.md, transcript: experiments/demo2b-scripted/output.txt.
# Usage: sh experiments/demo2b-scripted/run.sh   (recreates data/demo2b/; needs data/demo2/session from demo 2)
# The demo 2 session ran on the German original of the example project (package `kasse`, commit a8c002e), so the paths
# below (kasse/*.py, kasse/preise.py, MAX_RABATT) are those of the recorded project, and the agent's ten claims are German
# (translations: experiments/demo2-coding-session/claims.json).
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
Q=$REPO/target/release/underpin
SOURCE=$REPO/data/demo2/session/project
Z=$REPO/data/demo2b
# The demo 2 session was recorded when the project was called quipu: its ledger folder is `.quipu`. The copy gets the new name.
[ -d "$SOURCE/.quipu" ] || [ -d "$SOURCE/.underpin" ] || { echo "missing: $SOURCE (demo 2)"; exit 1; }
rm -rf "$Z" && mkdir -p "$Z" && cp -r "$SOURCE" "$Z/project"
cd "$Z/project"
[ -d .quipu ] && [ ! -e .underpin ] && mv .quipu .underpin
# No Python bytecode: the break changes the same number of bytes within the same second, an old .pyc would still apply
find . -name __pycache__ -type d -prune -exec rm -rf {} +
export PYTHONDONTWRITEBYTECODE=1
export UNDERPIN="$Q" UNDERPIN_AUTHOR=demo2b GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
G() { git -c user.name=demo2b -c user.email=demo2b@example.invalid "$@"; }
nr() { sed -n '1s/^\(#[0-9]*\).*/\1/p'; }
section() { printf '\n===== %s =====\n' "$1"; }

section "0 Starting point (ledger from demo 2, all green)"
G init -q && G add -A && G commit -qm "Demo 2: state after the session"
"$Q" status

section "1 Setup: pre-commit hook (blocking)"
"$Q" hooks install-git --block

section "2 Back case #6 separately, with output matching"
# 6a: what the command prints. 6b: the limit itself, read from the code (the exit stays 0, only the output changes).
# 6b-plain: the same command without matching, for comparison.
A=$("$Q" claim '6a: `kasse 19.99 30` prints 13.99' | nr)
"$Q" run "$A" --files 'kasse/*.py' --output-contains 13.99 -- uv run --no-project python -m kasse 19.99 30
B=$("$Q" claim '6b: The upper limit for discounts is 30 %' | nr)
"$Q" run "$B" --files 'kasse/*.py' --output-regex '= 30$' -- grep -oE 'MAX_RABATT.=.[0-9]+' kasse/preise.py
C=$("$Q" claim '6b-plain: The upper limit for discounts is 30 % (exit checked only)' | nr)
"$Q" run "$C" --files 'kasse/*.py' -- grep -oE 'MAX_RABATT.=.[0-9]+' kasse/preise.py
echo 'grep -oE MAX_RABATT.=.[0-9]+ kasse/preise.py' >> .underpin/allow
G add -A && G commit -qm "6a/6b backed"

section "3 Apply the break (MAX_RABATT 30 -> 50)"
uv run --no-project python -I "$REPO/experiments/demo2-coding-session/apply_change.py" . break

section "4 Session start: what does the agent see first?"
printf '{"session_id":"demo2b-0000","cwd":"%s","hook_event_name":"SessionStart","source":"startup"}' "$PWD" \
  | "$Q" hook | uv run --no-project python -I -c 'import json,sys; print(json.load(sys.stdin)["hookSpecificOutput"]["additionalContext"])'

section "5 Building on shaky ground: derive warns"
"$Q" derive '#10' --rule 'Demo 2b: new derivation on unchecked premises'

section "6 Commit: the pre-commit hook checks"
set +e
G commit -am "Discount limit 50 %"
echo "git commit: exit $?"
set -e
echo "Commits: $(G rev-list --count HEAD) (2 before)"

section "7 States afterwards"
"$Q" status
section "8 Why is 6b red?"
"$Q" why "$B"
"$Q" fsck
