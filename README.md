# braidonwhatley.com

My personal website: one server-rendered page in one small Rust binary.

- **Axum** serves the page, with **Askama** templates compiled in.
- There is no database and no JavaScript build.

## Running it

```sh
cargo run          # http://localhost:4100
cargo test
```

With [just](https://github.com/casey/just): `just dev`, `just check`.

## Layout

| Path | What it holds |
| --- | --- |
| `src/main.rs` | Start-up: port, listener, graceful shutdown |
| `src/pages.rs` | Routes, handlers and view models |
| `templates/` | Askama templates (`base`, `home`, `not_found`) |
| `static/` | Stylesheet, favicon and `robots.txt`, compiled into the binary |
| `tests/site.rs` | End-to-end tests through the router |

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `PORT` | `4100` | Port to listen on |
| `SITE_URL` | `https://braidonwhatley.com` | Origin used for canonical and Open Graph links |

`GET /healthz` answers `ok` for health checks.

## Deploying

Pushing to `main` runs the checks, builds the Docker image, pushes it to GHCR
and asks Coolify to deploy it (`.github/workflows/deploy.yml`). Pull requests
run the checks and build the image without pushing or deploying.
