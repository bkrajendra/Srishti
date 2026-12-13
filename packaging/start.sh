#!/bin/sh
# Srishti launcher: creates a world on first run, then runs it and serves the observer.
# Open http://127.0.0.1:8080/ once it says "observer API listening". Ctrl+C saves and stops.
set -e
cd "$(dirname "$0")"
if [ -z "$(./srishti-host worlds 2>/dev/null)" ]; then
    ./srishti-host init --name "${SRISHTI_WORLD_NAME:-Valley}" --seed "${SRISHTI_SEED:-42}"
fi
exec ./srishti-host run "$@"
