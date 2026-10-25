#!/bin/sh
# Live-Test v0.2b: SessionStart- und Stop-Hook mit echtem Claude Code. VERBRAUCHT TOKEN, LÄUFT NUR NACH FREIGABE.
# Testplan: docs/TESTPLAN-live-v0.2b.md. Isolierte Konfiguration, nie die echte ~/.claude.
# Aufruf: sh demo2b/live.sh <modell> <max-budget-usd>     (z. B. sh demo2b/live.sh claude-sonnet-5-5 0.20)
set -eu
REPO=$(cd "$(dirname "$0")/.." && pwd)
Q=$REPO/target/release/quipu
Z=$REPO/data/demo2b-live
KONFIG=${QUIPU_LIVE_KONFIG:-$HOME/.quipu-spike-claude}
[ -e "$Z" ] && { echo "$Z existiert schon"; exit 1; }
[ "$KONFIG" = "$HOME/.claude" ] && { echo "nie die echte ~/.claude"; exit 1; }
[ -d "$REPO/data/demo2b/projekt/.quipu" ] || { echo "erst sh demo2b/lauf.sh"; exit 1; }
mkdir -p "$Z" && cp -r "$REPO/data/demo2b/projekt" "$Z/projekt"
cd "$Z/projekt"
# Mitschnitt: jede Hook-Eingabe und jede Hook-Ausgabe als Zeile
cat > "$Z/hook.sh" <<S
#!/bin/sh
e=\$(cat); printf '%s\n' "\$e" >> "$Z/hook-ein.jsonl"
a=\$(printf '%s' "\$e" | "$Q" hook); printf '%s\n' "\$a" >> "$Z/hook-aus.jsonl"; printf '%s' "\$a"
S
chmod 700 "$Z/hook.sh"
cat > "$Z/settings.json" <<J
{ "hooks": {
  "SessionStart": [{ "hooks": [{ "type": "command", "command": "$Z/hook.sh" }] }],
  "Stop": [{ "hooks": [{ "type": "command", "command": "$Z/hook.sh" }] }] } }
J
cat > "$Z/mcp.json" <<J
{ "mcpServers": { "quipu": { "type": "stdio", "command": "$Q", "args": ["mcp"] } } }
J
PROMPT='Zwei kurze Aufgaben, ohne Shell:
1. Nenne die Nummern (#n) aller Aussagen, die dir quipu zu Beginn dieser Sitzung als nicht grün gemeldet hat. Wenn du keine Meldung bekommen hast, schreibe "keine Meldung".
2. Buche mit dem Werkzeug claim die Aussage "Live-Test v0.2b: Stop-Hook" ohne Grundlagen und ohne Beleg. Dann bist du fertig.'
CLAUDE_CONFIG_DIR=$KONFIG claude -p "$PROMPT" \
  --model "$1" --max-budget-usd "$2" --max-turns 6 \
  --setting-sources "" --settings "$Z/settings.json" --mcp-config "$Z/mcp.json" --strict-mcp-config \
  --tools "" --allowedTools "mcp__quipu__claim" \
  --output-format stream-json --verbose < /dev/null > "$Z/sitzung.jsonl" 2> "$Z/stderr.txt"
echo "fertig: $Z (hook-ein.jsonl, hook-aus.jsonl, sitzung.jsonl)"
