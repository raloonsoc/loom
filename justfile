lints := "-D warnings -W clippy::pedantic -W clippy::unwrap_used -W clippy::expect_used -W clippy::panic -W clippy::dbg_macro -W clippy::print_stdout -W clippy::print_stderr -W clippy::todo -W clippy::undocumented_unsafe_blocks"

format:
    cargo fmt --all

format-check:
    cargo fmt --all -- --check

lint:
    cargo clippy --workspace --all-targets -- {{lints}}

release-preflight: format-check lint
    cargo test --workspace
