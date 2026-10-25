#!/bin/sh
# Baut die Oberfläche nach web/dist (wird in die Rust-Binary eingebettet). Braucht Node >= 22, nur zum Bauen.
set -eu
cd "$(dirname "$0")"
npm ci --ignore-scripts
npm run build
echo "fertig: web/dist; danach: cargo build --release"
