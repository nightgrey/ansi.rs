set dotenv-load

export RUSTFLAGS := "-Awarnings --cap-lints allow"
export RUST_BACKTRACE := "full"

build:
    cargo build


# Run a binary
bench name="":
    #!/usr/bin/fish

    set -l items $(cargo metadata --no-deps --format-version=1 | jq -r ' .packages[] | select(.name == "kosmos") | .targets[] | select(.kind[] == "bench") | .name' | sort)
    set -l matches (string match -r -i ".*{{name}}.*" $items)
        if test (count $matches) -eq 1
            just _bench "$matches[1]"
        else
            just _bench (string split0 $items | fzy)
        end

_bench name:
    cargo bench --bench {{ name }}

# Run a binary
run name="inline":
	cargo run --quiet --example {{ name }}

# Run a binary and watch for changes
dev name="inline":
    #!/usr/bin/fish
    set -l items $(cargo metadata --no-deps --format-version=1 | jq -r ' .packages[] | select(.name == "kosmos") | .targets[] | select(.kind[] == "example") | .name' | sort)
    set -l matches (string match -r -i ".*{{name}}.*" $items)

    if test (count $matches) -eq 1
        just _dev "$matches[1]"
    else
        just _dev (string split0 $items | fzy)
    end

[private]
_dev name:
	watchexec \
			  --on-busy-update=restart \
			  --clear=reset \
			  --quiet \
			  --shell=none \
			  --no-process-group \
			  -e rs,rs \
			  -- cargo run --quiet --example {{ name }}

# Format and clippy all code
fmt:
	cargo fmt --all
	cargo clippy --fix --allow-dirty --all

# Clean build artifacts
clean:
	cargo clean

