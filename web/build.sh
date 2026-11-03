#!/bin/sh
# Builds the UI into web/dist (embedded into the Rust binary). Needs Node >= 22, only for building.
set -eu
cd "$(dirname "$0")"
npm ci --ignore-scripts
npm run build
echo "done: web/dist; next: cargo build --release"
