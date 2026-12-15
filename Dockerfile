# Build the site into one static-ish binary, then ship only that binary.
# Templates and assets are compiled in, so the runtime image needs nothing else.
ARG RUST_VERSION=1
ARG DEBIAN_VERSION=trixie

FROM docker.io/rust:${RUST_VERSION}-slim-${DEBIAN_VERSION} AS builder

WORKDIR /app

# Build the dependencies on their own first, so they stay cached until
# Cargo.toml, Cargo.lock or the vendored chess engine changes.
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN mkdir src \
    && echo 'fn main() {}' > src/main.rs \
    && touch src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

# Now the site itself.
COPY src src
COPY templates templates
COPY static static
RUN touch src/main.rs src/lib.rs \
    && cargo build --release --locked

FROM docker.io/debian:${DEBIAN_VERSION}-slim

WORKDIR /app
COPY --from=builder /app/target/release/braidonwhatley /app/braidonwhatley

# The same port the Phoenix release listened on.
ENV PORT=4100
EXPOSE 4100

USER nobody

CMD ["/app/braidonwhatley"]
