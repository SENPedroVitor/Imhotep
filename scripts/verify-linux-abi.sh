#!/usr/bin/env bash
# Reject release executables linked against a newer glibc than the declared baseline.
set -euo pipefail
if [[ $# -lt 2 || ! "$1" =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?$ ]]; then
  echo "Usage: $0 MAX_GLIBC EXECUTABLE [EXECUTABLE...]" >&2
  exit 2
fi
baseline="$1"
shift
for binary in "$@"; do
  # Read the ELF version-needs section, not symbol strings or the build host version.
  versions=$(readelf --wide --version-info "$binary" | awk '
    /^Version needs section/ { needs=1; next }
    /^Version .* section/ { needs=0 }
    needs {
      for (i=1; i<NF; i++)
        if ($i == "Name:" && $(i+1) ~ /^GLIBC_[0-9]+\.[0-9]+(\.[0-9]+)?$/) {
          sub(/^GLIBC_/, "", $(i+1)); print $(i+1)
        }
    }')
  if [[ -z "$versions" ]]; then
    echo "No GLIBC version requirements found in $binary" >&2
    exit 1
  fi
  required=$(printf '%s\n' "$versions" | sort -Vu | tail -n1)
  if [[ "$(printf '%s\n%s\n' "$baseline" "$required" | sort -V | tail -n1)" != "$baseline" ]]; then
    echo "$binary requires GLIBC $required, above release baseline $baseline" >&2
    exit 1
  fi
  printf '%s: GLIBC %s <= %s\n' "$binary" "$required" "$baseline"
done
