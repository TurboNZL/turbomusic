#!/usr/bin/env bash
# Checks the Rust core against the TypeScript rules on a COPY of a real library: lists, ratings, covers, credits, filters and sorting must come out the same.
#   scripts/check-core.sh <backup.db>      (Settings > Backup > Export database; never the file a running server has open)
# The library is only read, here on this computer. The answers sit in a temporary folder that is deleted at the end.
set -euo pipefail
[ -f "${1:-}" ] || { echo "Which backup? scripts/check-core.sh <backup.db>" >&2; exit 2; }
db=$(realpath "$1"); cd "$(dirname "$0")/.."
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; chmod 700 "$tmp"
export TURBOMUSIC_LIBRARY_COPY="$db" TURBOMUSIC_LIBRARY_ANSWERS="$tmp/answers.json"
(cd apps/web && npx vitest run test/library.vectors.test.ts -t 'copy of a real library')
(cd native && cargo test --release -p turbomusic-core --test vectors -- --ignored --nocapture library_copy)
