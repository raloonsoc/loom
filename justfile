lints := "-D warnings -W clippy::pedantic -W clippy::unwrap_used -W clippy::expect_used -W clippy::panic -W clippy::dbg_macro -W clippy::print_stdout -W clippy::print_stderr -W clippy::todo -W clippy::undocumented_unsafe_blocks"

format:
    cargo fmt --all

format-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --workspace --all-targets -- {{lints}}

gpui-boundary:
    #!/usr/bin/env bash
    set -euo pipefail
    graph="$(cargo tree --workspace --exclude loom-ui --exclude loom-ui-rune --exclude loom-app --edges normal --target all --prefix none --format '{p}')"
    offenders="$(sed -nE 's/^((gpui[^ ]*|rune|rune-[^ ]*) v[^ ]*).*/\1/p' <<<"${graph}" | sort -u)"
    if [[ -n "${offenders}" ]]; then
        printf '%s\n' "${offenders}"
        echo "error: gpui and rune may only reach loom-ui, loom-ui-rune, and loom-app" >&2
        exit 1
    fi

release-preflight: format-check lint gpui-boundary
    cargo test --workspace
