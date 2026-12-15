//! Braidon Whatley's personal website: two server-rendered pages and a chess
//! puzzle, in one small binary with its templates and assets compiled in.

mod pages;
pub mod puzzle;

pub use pages::{app, Config};
