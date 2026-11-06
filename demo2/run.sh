#!/bin/sh
# Demo 2: one agent session (Claude Code, isolated configuration) in the example project. RUNS ONLY AFTER APPROVAL.
# The prompt (demo2/prompt.md) and the example project (demo2/project, package `checkout`) are English translations;
# the recorded run (2026-10-24) used the German originals at commit 984025a (demo2/projekt, package `kasse`).
# The project was called quipu until 2026-11-06. The preregistered prompt names the MCP tools `mcp__quipu__*`, so the
# server is registered under that old name here; the binary is underpin.
# Usage: sh demo2/run.sh <model> <max-budget-usd>
set -e
REPO=$(cd "$(dirname "$0")/.." && pwd)
Q=$REPO/target/release/underpin
Z=$REPO/data/demo2/session
[ -e "$Z" ] && { echo "$Z already exists"; exit 1; }
mkdir -p "$Z" && cp -r "$REPO/demo2/project" "$Z/project"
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
CLAUDE_CONFIG_DIR=$HOME/.quipu-spike-claude claude -p "$(sed 1d "$REPO/demo2/prompt.md")" \
  --model "$1" --max-budget-usd "$2" --max-turns 80 \
  --setting-sources "" --settings "$Z/settings.json" --mcp-config "$Z/mcp.json" --strict-mcp-config \
  --tools "Bash,Read,Glob,Grep" \
  --allowedTools "Read" "Glob" "Grep" "Bash(uv run --no-project python -m unittest:*)" "Bash(uv run --no-project python -m checkout:*)" \
    "mcp__quipu__claim" "mcp__quipu__derive" "mcp__quipu__observations" "mcp__quipu__attach" "mcp__quipu__status" "mcp__quipu__why" \
  --output-format stream-json --verbose < /dev/null > "$Z/session.jsonl" 2> "$Z/stderr.txt"
echo "done: $Z"
