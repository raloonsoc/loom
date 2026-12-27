#!/usr/bin/env bash
set -euo pipefail

version="$1"
manifest="Cargo.toml"
section='/^\[workspace\.package\]/,/^\[/'

current="$(sed -nE "${section} s/^version = \"([^\"]*)\".*/\1/p" "${manifest}")"

if [[ -z "${current}" ]]; then
    echo "error: ${manifest} has no workspace version" >&2
    exit 1
fi

if [[ "${current}" == "${version}" ]]; then
    exit 0
fi

rewritten="$(mktemp)"
awk -v version="${version}" '
    /^\[/ { in_package = /^\[workspace\.package\]/ }
    in_package && /^version = / { sub(/"[^"]*"/, "\"" version "\"") }
    { print }
' "${manifest}" > "${rewritten}"
cat "${rewritten}" > "${manifest}"
rm "${rewritten}"

cargo update --workspace
