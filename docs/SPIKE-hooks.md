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

## Empirische Prüfung: OFFEN

Versuch mit isolierter Konfiguration: `CLAUDE_CONFIG_DIR=<scratchpad>/hookspike/cfg claude -p … --setting-sources "" --settings spike.json`.
Ergebnis: `Not logged in`. In der isolierten Konfiguration gibt es keine Anmeldung. Auf die echte `~/.claude` bin ich bewusst nicht ausgewichen.
Die Befunde oben sind deshalb **nur aus der Dokumentation**, nicht beobachtet. Für die Prüfung muss sich der Mensch
einmalig in einer isolierten Konfiguration anmelden. Vorher geht eine Rückfrage an ihn.
