#!/bin/sh
# Demo 2: eine Agentensitzung (Claude Code, isolierte Konfiguration) im Beispielprojekt. LÄUFT NUR NACH FREIGABE.
# Aufruf: sh demo2/lauf.sh <modell> <max-budget-usd>
set -e
REPO=$(cd "$(dirname "$0")/.." && pwd)
Q=$REPO/target/release/quipu
Z=$REPO/data/demo2/sitzung
[ -e "$Z" ] && { echo "$Z existiert schon"; exit 1; }
mkdir -p "$Z" && cp -r "$REPO/demo2/projekt" "$Z/projekt"
cd "$Z/projekt" && "$Q" init > /dev/null
printf '%s\n' 'uv run --no-project python -m unittest *' 'uv run --no-project python -m unittest' 'uv run --no-project python -m kasse *' > .quipu/erlaubt
cat > "$Z/settings.json" <<J
{ "hooks": {
  "PostToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "$Q hook" }] }],
  "PostToolUseFailure": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "$Q hook" }] }],
  "Stop": [{ "hooks": [{ "type": "command", "command": "$Q hook" }] }] } }
J
cat > "$Z/mcp.json" <<J
{ "mcpServers": { "quipu": { "type": "stdio", "command": "$Q", "args": ["mcp"] } } }
J
CLAUDE_CONFIG_DIR=$HOME/.quipu-spike-claude claude -p "$(cat "$REPO/demo2/prompt.md")" \
  --model "$1" --max-budget-usd "$2" --max-turns 80 \
  --setting-sources "" --settings "$Z/settings.json" --mcp-config "$Z/mcp.json" --strict-mcp-config \
  --tools "Bash,Read,Glob,Grep" \
  --allowedTools "Read" "Glob" "Grep" "Bash(uv run --no-project python -m unittest:*)" "Bash(uv run --no-project python -m kasse:*)" \
    "mcp__quipu__claim" "mcp__quipu__derive" "mcp__quipu__beobachtungen" "mcp__quipu__attach" "mcp__quipu__status" "mcp__quipu__why" \
  --output-format stream-json --verbose < /dev/null > "$Z/sitzung.jsonl" 2> "$Z/stderr.txt"
echo "fertig: $Z"
