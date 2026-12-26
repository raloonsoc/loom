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
    reject() {
        local offenders
        offenders="$(sed -nE "s/^(($1) v[^ ]*).*/\1/p" <<<"$3" | sort -u)"
        if [[ -n "${offenders}" ]]; then
            printf '%s\n' "${offenders}"
            echo "error: $2" >&2
            exit 1
        fi
    }
    tree() {
        cargo tree --locked --target all --prefix none --format '{p}' "$@"
    }
    gpui_graph="$(tree --workspace --exclude loom-ui --exclude loom-app --edges normal,build,dev)"
    reject 'gpui[^ ]*|loom-ui' "gpui may only reach loom-ui and loom-app" "${gpui_graph}"
    rune_graph="$(tree --workspace --exclude loom-ui-rune --exclude loom-app --edges normal,build,dev)"
    app_graph="$(tree --package loom-app --edges normal,build)"
    reject 'rune|rune-[^ ]*|loom-ui-rune' "rune may only reach loom-ui-rune and the development targets of loom-app" "${rune_graph}"$'\n'"${app_graph}"

release-preflight: format-check lint gpui-boundary
    cargo test --workspace
