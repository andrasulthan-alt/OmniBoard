//! OmniBoard's keyboard logic, with no Android code in it.
//!
//! The Android app only draws what this crate describes and carries out the
//! actions it returns. Everything here is plain Rust and is tested on any computer.

pub mod api;
pub mod emoji;
mod emoji_words;
pub mod field;
pub mod keyboard;
pub mod layout;
pub mod strip;
pub mod trackpad;

pub use api::{call, error_json};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
