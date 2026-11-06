#!/bin/sh
# Demo 2: one agent session (Claude Code, isolated configuration) in the example project. RUNS ONLY AFTER APPROVAL.
# The prompt (prompt.md) and the example project (project/, package `checkout`) are English translations; the recorded
# run (2026-10-24) used the German originals at commit a8c002e (then `demo2/projekt`, package `kasse`).
# The project was called quipu until 2026-11-06. The preregistered prompt names the MCP tools `mcp__quipu__*`, so the
# server is registered under that old name here; the binary is underpin.
# Usage: sh experiments/demo2-coding-session/run.sh <model> <max-budget-usd>
set -e
REPO=$(cd "$(dirname "$0")/../.." && pwd)
Q=$REPO/target/release/underpin
Z=$REPO/data/demo2/session
[ -e "$Z" ] && { echo "$Z already exists"; exit 1; }
mkdir -p "$Z" && cp -r "$REPO/experiments/demo2-coding-session/project" "$Z/project"
cd "$Z/project" && "$Q" init > /dev/null
printf '%s\n' 'uv run --no-project python -m unittest *' 'uv run --no-project python -m unittest' 'uv run --no-project python -m checkout *' > .underpin/allow
cat > "$Z/settings.json" <<J
{ "hooks": {
  "PostToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "$Q hook" }] }],
  "PostToolUseFailure": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "$Q hook" }] }],
  "Stop": [{ "hooks": [{ "type": "command", "command": "$Q hook" }] }] } }
J
cat > "$Z/mcp.json" <<J
{ "mcpServers": { "quipu": { "type": "stdio", "command": "$Q", "args": ["mcp"] } } }
J
CLAUDE_CONFIG_DIR=${UNDERPIN_LIVE_CONFIG:-$HOME/.underpin-spike-claude}
[ "$CLAUDE_CONFIG_DIR" = "$HOME/.claude" ] && { echo "never the real ~/.claude"; exit 1; }
CLAUDE_CONFIG_DIR=$CLAUDE_CONFIG_DIR claude -p "$(sed 1d "$REPO/experiments/demo2-coding-session/prompt.md")" \
  --model "$1" --max-budget-usd "$2" --max-turns 80 \
  --setting-sources "" --settings "$Z/settings.json" --mcp-config "$Z/mcp.json" --strict-mcp-config \
  --tools "Bash,Read,Glob,Grep" \
  --allowedTools "Read" "Glob" "Grep" "Bash(uv run --no-project python -m unittest:*)" "Bash(uv run --no-project python -m checkout:*)" \
    "mcp__quipu__claim" "mcp__quipu__derive" "mcp__quipu__observations" "mcp__quipu__attach" "mcp__quipu__status" "mcp__quipu__why" \
  --output-format stream-json --verbose < /dev/null > "$Z/session.jsonl" 2> "$Z/stderr.txt"
echo "done: $Z"
