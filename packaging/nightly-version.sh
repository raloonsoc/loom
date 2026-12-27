#!/usr/bin/env bash
set -euo pipefail

date="${NIGHTLY_DATE:-$(date -u +%Y%m%d)}"
always="${NIGHTLY_ALWAYS:-false}"
nightly_tags='v*-nightly.*'
published_tag='^v[0-9]+\.[0-9]+\.[0-9]+(-nightly\.[0-9]{8})?$'

tag_exists() {
    git rev-parse --quiet --verify "refs/tags/$1" > /dev/null
}

skip() {
    echo "no nightly: $1" >&2
    echo "version="
    exit 0
}

base="$(sed -nE '/^\[workspace\.package\]/,/^\[/ s/^version = "([^"]*)".*/\1/p' Cargo.toml)"

if [[ ! "${base}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "error: Cargo.toml has no MAJOR.MINOR.PATCH workspace version" >&2
    exit 1
fi

while tag_exists "v${base}"; do
    base="${base%.*}.$(( ${base##*.} + 1 ))"
done

version="${base}-nightly.${date}"

if [[ "${always}" != "true" ]]; then
    head_tags="$(git tag --points-at HEAD)"
    if grep -qE "${published_tag}" <<< "${head_tags}"; then
        skip "HEAD is already published"
    fi
    if tag_exists "v${version}"; then
        skip "v${version} already exists"
    fi
    last="$(git tag --list "${nightly_tags}" --sort=-version:refname | sed -n '1p')"
    if [[ -n "${last}" ]] && git diff --quiet "${last}" HEAD; then
        skip "nothing changed since ${last}"
    fi
fi

echo "version=${version}"
