This is a small Rust web application: an Axum server with Askama templates. See `README.md` for the layout.

## Project guidelines

- Run `just check` (or the three commands in it) when you are done with a
  change, and fix anything it reports. CI runs the same checks.
- Keep the server stateless. Every handler is a pure function of the request.
- Templates and static files are compiled into the binary (`include_str!` and
  Askama), so there is no asset pipeline. Do not add one for small changes.
- The Content-Security-Policy in `src/pages.rs` forbids inline styles and
  inline scripts. Put styles in `static/site.css`.
- Prefer the standard library and the existing dependencies. Add a crate only
  when it removes real complexity.
