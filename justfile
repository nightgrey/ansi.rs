test:
    cargo test

# Run an example: `just run document` or `just run immediate`
run name:
    cargo run --quiet -p kosmos --example {{name}}

# Re-run an example on file changes: `just watch document`
watch name:
    cargo watch -q -c -x "run --quiet -p kosmos --example {{name}}"

# Format and lint-fix the whole workspace
fmt:
    cargo fmt --all
    cargo clippy --fix --allow-dirty --all

# Remove build artifacts
clean:
    cargo clean
