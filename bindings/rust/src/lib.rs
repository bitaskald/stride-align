//! SIMD-accelerated Unicode string matching and sequence alignment.
//!
//! The crate compiles the portable detector and each supported ISA backend as
//! separate native libraries. On first use it loads the detector, checks the
//! current CPU, and imports the best compatible backend. Set
//! `STRIDE_ALIGN_RUST_BACKEND=generic` (or a compatible backend name) before
//! the first call to override automatic selection.

mod algorithms;
mod alignment;
mod backend;
mod batch;
mod dtw;
mod error;
mod ffi;
mod keyboard;
mod matrix;
mod phonetic;
mod score;

pub use algorithms::*;
pub use alignment::*;
pub use backend::{
    available_backends, backend, backend_is_available, detect_best_backend,
    stride_available_backends, stride_backend, BackendKind, BackendRecord,
};
pub use batch::*;
pub use dtw::*;
pub use error::{Error, Result};
pub use keyboard::*;
pub use matrix::*;
pub use phonetic::*;
pub use score::*;

/// Returns the crate version, kept in lockstep with the Python distribution.
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
