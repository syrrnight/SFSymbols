#!/usr/bin/env bash
# Run a command; on failure, surface compiler errors as GitHub annotations.
set -uo pipefail
log=$(mktemp)
"$@" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
if [ "$status" -ne 0 ]; then
  grep -E "^(error|warning: unused)|: error|^ +--> |panicked|FAILED" "$log" | head -40 |
    awk '{printf "%s%%0A", $0}' | sed 's/^/::error title=build output::/'
  echo
fi
exit "$status"
