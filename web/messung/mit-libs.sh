#!/bin/sh
# Führt einen Befehl mit den benutzerlokal entpackten Debian-Bibliotheken für Playwright-Chromium aus
# (nur für diesen Aufruf; siehe messung/LIBS.md). Beispiel: messung/mit-libs.sh node messung/messen.mjs http://127.0.0.1:7891
Z="${PW_LIBS:-$HOME/.local/lib/pw-libs}"
export LD_LIBRARY_PATH="$Z/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export FONTCONFIG_FILE="$Z/etc/fonts/fonts.conf"
exec "$@"
