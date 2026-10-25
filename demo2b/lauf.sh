#!/bin/sh
# Demo 2b (v0.2b): quipu meldet sich selbst. Ohne Agent und ohne Token, auf einer Kopie des Demo-2-Buchs.
# Vorgaben: docs/VORGABEN-v0.2b.md. Ergebnis: demo2b/ERGEBNIS.md.
# Aufruf: sh demo2b/lauf.sh   (legt data/demo2b/ neu an; braucht data/demo2/sitzung aus Demo 2)
set -eu
REPO=$(cd "$(dirname "$0")/.." && pwd)
Q=$REPO/target/release/quipu
QUELLE=$REPO/data/demo2/sitzung/projekt
Z=$REPO/data/demo2b
[ -d "$QUELLE/.quipu" ] || { echo "fehlt: $QUELLE (Demo 2)"; exit 1; }
rm -rf "$Z" && mkdir -p "$Z" && cp -r "$QUELLE" "$Z/projekt"
cd "$Z/projekt"
# Kein Python-Bytecode: Der Bruch ändert gleich viele Bytes in derselben Sekunde, eine alte .pyc gälte sonst weiter
find . -name __pycache__ -type d -prune -exec rm -rf {} +
export PYTHONDONTWRITEBYTECODE=1
export QUIPU="$Q" QUIPU_AUTOR=demo2b GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
G() { git -c user.name=demo2b -c user.email=demo2b@example.invalid "$@"; }
nr() { sed -n '1s/^\(#[0-9]*\).*/\1/p'; }
abschnitt() { printf '\n===== %s =====\n' "$1"; }

abschnitt "0 Ausgangslage (Buch aus Demo 2, alles grün)"
G init -q && G add -A && G commit -qm "Demo 2: Stand nach der Sitzung"
"$Q" status

abschnitt "1 Einrichtung: pre-commit-Hook (blockierend)"
"$Q" hooks install-git --blockieren

abschnitt "2 Fall #6 getrennt belegen, mit Ausgabe-Abgleich"
# 6a: was der Befehl ausgibt. 6b: die Obergrenze selbst, aus dem Code gelesen (Exit bleibt 0, nur die Ausgabe ändert sich).
# 6b-ohne: derselbe Befehl ohne Abgleich, zum Vergleich.
A=$("$Q" claim '6a: `kasse 19.99 30` gibt 13.99 aus' | nr)
"$Q" run "$A" --dateien 'kasse/*.py' --ausgabe-enthaelt 13.99 -- uv run --no-project python -m kasse 19.99 30
B=$("$Q" claim '6b: Die Obergrenze für Rabatte ist 30 %' | nr)
"$Q" run "$B" --dateien 'kasse/*.py' --ausgabe-regex '= 30$' -- grep -oE 'MAX_RABATT.=.[0-9]+' kasse/preise.py
C=$("$Q" claim '6b-ohne: Die Obergrenze für Rabatte ist 30 % (nur Exit geprüft)' | nr)
"$Q" run "$C" --dateien 'kasse/*.py' -- grep -oE 'MAX_RABATT.=.[0-9]+' kasse/preise.py
echo 'grep -oE MAX_RABATT.=.[0-9]+ kasse/preise.py' >> .quipu/erlaubt
G add -A && G commit -qm "6a/6b belegt"

abschnitt "3 Bruch anwenden (MAX_RABATT 30 -> 50)"
uv run --no-project python -I "$REPO/demo2/aendern.py" . bruch

abschnitt "4 Sitzungsstart: Was sieht der Agent zu Beginn?"
printf '{"session_id":"demo2b-0000","cwd":"%s","hook_event_name":"SessionStart","source":"startup"}' "$PWD" \
  | "$Q" hook | uv run --no-project python -I -c 'import json,sys; print(json.load(sys.stdin)["hookSpecificOutput"]["additionalContext"])'

abschnitt "5 Weiterbauen auf Wackeligem: derive warnt"
"$Q" derive '#10' --regel 'Demo 2b: neue Ableitung auf ungeprüften Grundlagen'

abschnitt "6 Commit: der pre-commit-Hook prüft"
set +e
G commit -am "Rabattgrenze 50 %"
echo "git commit: Exit $?"
set -e
echo "Commits: $(G rev-list --count HEAD) (vorher 2)"

abschnitt "7 Zustände danach"
"$Q" status
abschnitt "8 Warum ist 6b rot?"
"$Q" why "$B"
"$Q" fsck
