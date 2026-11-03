#!/bin/sh
# Runs a command with the user-locally unpacked Debian libraries for Playwright Chromium
# (only for this call; see measure/LIBS.md). Example: measure/with-libs.sh node measure/fps.mjs http://127.0.0.1:7891
Z="${PW_LIBS:-$HOME/.local/lib/pw-libs}"
export LD_LIBRARY_PATH="$Z/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export FONTCONFIG_FILE="$Z/etc/fonts/fonts.conf"
exec "$@"
