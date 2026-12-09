#!/usr/bin/env bash
set -euo pipefail

version="$1"
changelog="${2:-CHANGELOG.md}"

notes="$(awk -v heading="## [${version}]" '
    index($0, heading) == 1 { found = 1; next }
    found && (/^## \[/ || /^\[[^]]+\]: /) { exit }
    found { print }
' "${changelog}")"

if [[ -z "${notes//[[:space:]]/}" ]]; then
    echo "error: ${changelog} has no notes for ${version}" >&2
    exit 1
fi

printf '%s\n' "${notes}"
