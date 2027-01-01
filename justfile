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
    gpui_graph="$(tree --workspace --edges normal,build,dev)"
    reject 'gpui[^ ]*' "gpui crates must not remain in the dependency graph" "${gpui_graph}"
    rune_graph="$(tree --workspace --exclude loom-ui --exclude loom-app --edges normal,build,dev)"
    reject 'rune|rune-[^ ]*|loom-ui' "rune may only reach loom-ui and loom-app" "${rune_graph}"

frame-cost:
    cargo test --release -p loom-ui --lib print_what_each_screen_costs -- --ignored --nocapture

wait-times:
    cargo test --release -p loom-ui --lib print_how_long_people_wait -- --ignored --nocapture
    cargo test --release -p loom-subsonic --test client print_how_long_an_answer_takes_to_read -- --ignored --nocapture

release-preflight: format-check lint gpui-boundary
    cargo test --workspace
