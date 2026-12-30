#!/bin/sh
# Fails if floating point appears in game-core (BLUEPRINT 6.1 and 14.1).
set -eu
cd "$(dirname "$0")/.."

status=0
grep -rnE '(^|[^A-Za-z])(f16|f32|f64|f128)([^A-Za-z0-9]|$)' crates/game-core --include='*.rs' || status=$?
case "$status" in
    0) echo "error: floating point found in game-core" >&2; exit 1 ;;
    1) echo "game-core: no floating point" ;;
    *) exit "$status" ;;
esac
