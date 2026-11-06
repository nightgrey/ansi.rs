set dotenv-load

# Run a binary
run name:
	cargo run --quiet --example {{ name }}

# Run a binary and watch for changes
dev name="inline":
    #!/usr/bin/fish
    set -l items $(cargo metadata --no-deps --format-version=1 | rg 'inline' | jq -r ' .packages[] | select(.name == "kosmos") | .targets[] | select(.kind[] == "example") | .name' | sort)
    if contains {{name}} $items
        just _dev {{name}}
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

