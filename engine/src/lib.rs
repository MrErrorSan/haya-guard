//! Haya Guard's engine: what counts as 18+, the guards that block it, and the background service that keeps them on.
pub mod config;
pub mod core;
pub mod dns;
pub mod gate;
pub mod page;
pub mod proto;
pub mod rules;

#[cfg(windows)]
pub mod client;
#[cfg(windows)]
pub mod win;
