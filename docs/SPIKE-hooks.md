# Spike: Claude-Code-Hooks für Befehlsbeobachtungen (M0)

Stand 23.10.2026, Claude Code 2.1.309.

## Fragen

1. Feuert `PostToolUse` bei Exit ≠ 0?
2. Steht der Exit-Code im Payload?

## Befund laut offizieller Dokumentation (code.claude.com/docs/en/hooks, gelesen am 23.10.2026)

- `PostToolUse` läuft nur nach **erfolgreichem** Werkzeugaufruf. Bei Bash enthält `tool_response` die Felder
  `stdout`, `stderr`, `interrupted` und `isImage`, aber **keinen Exit-Code**. Erfolg bedeutet Exit 0.
- Bei Exit ≠ 0 feuert stattdessen **`PostToolUseFailure`**. Die Felder sind `error`, `is_interrupt` und `duration_ms`.
  Die erste Zeile von `error` lautet `Exit code N`. Fehlt sie, konnte die Shell nicht starten, und der Exit gilt als unbekannt.
  Lange Ausgaben werden in der Mitte gekürzt.
- Gemeinsame Felder: `session_id`, `transcript_path`, `cwd`, `tool_use_id`, `hook_event_name`, außerdem `agent_id`, wenn ein Subagent den Aufruf macht.

## Folgerung für M3

Der Hook abonniert **beide** Ereignisse und erzeugt `beobachtung(argv, exit, ausgabe_hash)`:
- `PostToolUse`: exit = 0, Ausgabe-Hash über stdout + stderr.
- `PostToolUseFailure`: exit = N aus der ersten Zeile, sonst `null`. Der Ausgabe-Hash bezieht sich auf den (eventuell gekürzten) Fehlertext und gilt als nicht vergleichbar.

Grenzen:
- `cmd || true` meldet Exit 0.
- Für Hintergrundbefehle (`run_in_background`) gibt es kein Endergebnis. Sie werden als `exit: null` gebucht.

## Empirische Prüfung (24.10.2026, Claude Code 2.1.310, ein Lauf)

Isolierte Konfiguration `CLAUDE_CONFIG_DIR=~/.quipu-spike-claude`, `claude -p` mit `--setting-sources ""`,
`--settings` (Hooks), `--mcp-config` + `--strict-mcp-config`, Modell Sonnet 5.5, 7 vorgegebene Schritte.
Die echte `~/.claude` blieb unberührt (Prüfsumme von `settings.json` vorher und nachher gleich).

Beobachtet:
- **Hooks:** `ls fehlt.txt` löst `PostToolUseFailure` aus, `error` beginnt mit `Exit code 2`. `echo spike-ok` löst
  `PostToolUse` aus, `tool_response` enthält keinen Exit-Code. Damit ist die Dokumentation bestätigt.
  Zusätzliche Felder im Payload: `prompt_id`, `permission_mode`, `effort`, `duration_ms`.
- **MCP-Ära:** Claude Code spricht die moderne Ära: zuerst `server/discover` mit `_meta`
  `io.modelcontextprotocol/protocolVersion = 2026-07-28`, `clientInfo` und `clientCapabilities`
  (roots, elicitation, extension tasks). Danach `tools/list` und 6 × `tools/call`, kein `initialize`.
- **Sitzung:** `CLAUDE_CODE_SESSION_ID` kommt im MCP-Server an und ist gleich `session_id` im Hook-Payload.
  Buchungen über MCP und Hook tragen deshalb denselben Autor `claude:8c50287e`.
- **Ablauf:** beobachtungen → claim → attach (`exit: ungleich0`) → claim → attach → status, alles erfolgreich.
  Beide Aussagen sind grün, `fsck` ok.
- **Nicht beobachtet:** ob der `Stop`-Hook gefeuert hat. Alle Aussagen waren grün, also hätte er keine Meldung erzeugt,
  und sein Payload wurde nicht mitgeschnitten. Er bleibt **ungeprüft**.

Verbrauch: 18 Input-, 9.145 Cache-Schreib-, 164.867 Cache-Lese- und 639 Output-Token, 10 Turns, 0,06 USD.
