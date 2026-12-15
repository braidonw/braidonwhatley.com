# braidonwhatley.com

My personal website: two server-rendered pages and a chess puzzle, in one small
Rust binary.

- **Axum** serves the pages, with **Askama** templates compiled in.
- **`crates/chess_core`** is a pinned copy of my chess engine's rules crate. It
  checks every move in the puzzle and proves each position is a forced mate.
  See its `VENDOR.md`.
- There is no database and no JavaScript build. The puzzle's state lives in the
  URL, so every square is an ordinary link and the page works with scripts
  off. `static/play.js` only swaps the board in place to save a page load.

## Running it

```sh
cargo run          # http://localhost:4100
cargo test --workspace
```

With [just](https://github.com/casey/just): `just dev`, `just check`.

## Layout

| Path | What it holds |
| --- | --- |
| `src/main.rs` | Start-up: port, listener, graceful shutdown |
| `src/pages.rs` | Routes, handlers and view models |
| `src/puzzle.rs` | The puzzles, the defender and the game rules |
| `templates/` | Askama templates (`base`, `home`, `play`, `not_found`) |
| `static/` | Stylesheet, puzzle script, favicon and `robots.txt`, compiled into the binary |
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
