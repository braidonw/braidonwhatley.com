This is a small Rust web application: an Axum server with Askama templates and
a vendored chess engine. See `README.md` for the layout.

## Project guidelines

- Run `just check` (or the three commands in it) when you are done with a
  change, and fix anything it reports. CI runs the same checks.
- `crates/chess_core` is a pinned, unmodified copy of an upstream crate. Do not
  edit or reformat it. To update it, follow `crates/chess_core/VENDOR.md`.
- Keep the server stateless. The puzzle's whole state is in the URL
  (`line`, `sel`, `tries`), and every handler is a pure function of the request.
- Keep the puzzle working without JavaScript. Squares and buttons are links;
  `static/play.js` is an enhancement only.
- Templates and static files are compiled into the binary (`include_str!` and
  Askama), so there is no asset pipeline. Do not add one for small changes.
- The Content-Security-Policy in `src/pages.rs` forbids inline styles and
  inline scripts. Put styles in `static/site.css`.
- Every curated puzzle must be a forced mate in exactly `mate_in` moves. The
  test `every_puzzle_is_a_forced_mate_in_exactly_its_count` proves it.
- Prefer the standard library and the existing dependencies. Add a crate only
  when it removes real complexity.
