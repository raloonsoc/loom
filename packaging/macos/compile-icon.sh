#!/usr/bin/env bash
set -euo pipefail

resources="$1"
root="$(cd "$(dirname "$0")/../.." && pwd)"
partial_plist="$(mktemp)"
trap 'rm -f "${partial_plist}"' EXIT

xcrun actool "${root}/assets/brand/loom.icon" \
    --compile "${resources}" \
    --app-icon loom \
    --platform macosx \
    --minimum-deployment-target "$(plutil -extract LSMinimumSystemVersion raw "${root}/packaging/macos/Info.plist")" \
    --output-partial-info-plist "${partial_plist}" \
    --errors --warnings

for output in Assets.car loom.icns; do
    if [[ ! -s "${resources}/${output}" ]]; then
        echo "error: actool did not produce ${output}" >&2
        exit 1
    fi
done

if LC_ALL=C grep -aqE 'icp4|icp5' "${resources}/loom.icns"; then
    echo "error: loom.icns has icp4 or icp5 entries, which macOS renders as noise" >&2
    exit 1
fi
