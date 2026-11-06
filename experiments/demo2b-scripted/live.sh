#!/bin/sh
# Live test v0.2b: SessionStart and Stop hook with real Claude Code. USES TOKENS, RUNS ONLY AFTER APPROVAL.
# Test plan: docs/dev/TESTPLAN-live-v0.2b.md. Isolated configuration, never the real ~/.claude.
# Usage: sh experiments/demo2b-scripted/live.sh <model> <max-budget-usd>     (e.g. sh experiments/demo2b-scripted/live.sh claude-sonnet-5-5 0.20)
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
Q=$REPO/target/release/underpin
Z=$REPO/data/demo2b-live
CONFIG=${UNDERPIN_LIVE_CONFIG:-$HOME/.underpin-spike-claude}
[ -e "$Z" ] && { echo "$Z already exists"; exit 1; }
[ "$CONFIG" = "$HOME/.claude" ] && { echo "never the real ~/.claude"; exit 1; }
[ -d "$REPO/data/demo2b/project/.underpin" ] || { echo "run sh experiments/demo2b-scripted/run.sh first"; exit 1; }
mkdir -p "$Z" && cp -r "$REPO/data/demo2b/project" "$Z/project"
cd "$Z/project"
# Trace: every hook input and every hook output as one line
cat > "$Z/hook.sh" <<S
#!/bin/sh
e=\$(cat); printf '%s\n' "\$e" >> "$Z/hook-in.jsonl"
a=\$(printf '%s' "\$e" | "$Q" hook); printf '%s\n' "\$a" >> "$Z/hook-out.jsonl"; printf '%s' "\$a"
S
chmod 700 "$Z/hook.sh"
cat > "$Z/settings.json" <<J
{ "hooks": {
  "SessionStart": [{ "hooks": [{ "type": "command", "command": "$Z/hook.sh" }] }],
  "Stop": [{ "hooks": [{ "type": "command", "command": "$Z/hook.sh" }] }] } }
J
cat > "$Z/mcp.json" <<J
{ "mcpServers": { "underpin": { "type": "stdio", "command": "$Q", "args": ["mcp"] } } }
J
PROMPT='Two short tasks, without a shell:
1. List the numbers (#n) of all claims that underpin reported to you as not green at the start of this session. If you got no report, write "no report".
2. Use the claim tool to record the claim "Live test v0.2b: Stop hook" without premises and without evidence. Then you are done.'
CLAUDE_CONFIG_DIR=$CONFIG claude -p "$PROMPT" \
  --model "$1" --max-budget-usd "$2" --max-turns 6 \
  --setting-sources "" --settings "$Z/settings.json" --mcp-config "$Z/mcp.json" --strict-mcp-config \
  --tools "" --allowedTools "mcp__underpin__claim" \
  --output-format stream-json --verbose < /dev/null > "$Z/session.jsonl" 2> "$Z/stderr.txt"
echo "done: $Z (hook-in.jsonl, hook-out.jsonl, session.jsonl)"
