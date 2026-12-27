#!/usr/bin/env bash
set -euo pipefail

keep="${1:-7}"

jq --raw-output --argjson keep "${keep}" '
    map(select(
        .isPrerelease == true
        and .isDraft == false
        and (.tagName | test("^v[0-9]+\\.[0-9]+\\.[0-9]+-nightly\\.[0-9]{8}$"))
    ))
    | sort_by(.tagName | split("-nightly.") | .[1])
    | reverse
    | .[$keep:]
    | .[].tagName
'
