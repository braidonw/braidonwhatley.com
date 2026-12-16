# Run the site at http://localhost:4100
dev:
    cargo run

# Everything CI checks.
check: fmt-check lint test

test:
    cargo test --locked

lint:
    cargo clippy --all-targets --locked -- -D warnings

fmt:
    cargo fmt

fmt-check:
    cargo fmt --check

# Build the production image.
image:
    docker build -t braidonwhatley .
