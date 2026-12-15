# Run the site at http://localhost:4100
dev:
    cargo run

# Everything CI checks.
check: fmt-check lint test

test:
    cargo test --workspace --locked

lint:
    cargo clippy -p braidonwhatley --all-targets --no-deps --locked -- -D warnings

# The vendored chess engine keeps its upstream formatting, so only the site
# crate is formatted here.
fmt:
    cargo fmt -p braidonwhatley

fmt-check:
    cargo fmt -p braidonwhatley --check

# Build the production image.
image:
    docker build -t braidonwhatley .
