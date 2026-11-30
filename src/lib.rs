//! # qmckl
//!
//! Safe Rust binding for the [QMCkl](https://trex-coe.github.io/qmckl)
//! quantum Monte Carlo kernel library.
//!
//! The crate wraps the v0.1 subset QMC=Chem 3 needs: context management
//! ([`Context`]), TREXIO input ([`Context::from_trexio`]), electrons and
//! nuclei (counts, charges, coordinates, repulsion energy, nuclear
//! distances), MO values with gradients and Laplacians ([`MoVgl`]),
//! electron–electron and electron–nucleus distances ([`EeDistance`],
//! [`EnDistance`]) and the adjugate ([`Context::adjugate`]). It is
//! **not** a mirror of the 242-function C API — `PLAN.md` §2 lists
//! what is deliberately out of scope for v0.1.
//!
//! ## Requirements
//!
//! QMCkl **>= 1.2, < 2** (the `num_threads` accessors used by
//! [`Context::set_threads`] do not exist in the v1.1.0 release), built
//! with TREXIO for [`Context::from_trexio`], found through pkg-config or
//! the `QMCKL_DIR` environment variable (see `build.rs`).
//!
//! Dynamic linking is the default and no rpath is embedded, so
//! `LD_LIBRARY_PATH` must include the QMCkl and TREXIO library
//! directories at run time.
//!
//! ## Safety
//!
//! All `unsafe` code is confined to the private `sys` module (one thin
//! safe wrapper per C declaration); the rest of the crate compiles under
//! `#![deny(unsafe_code)]`. [`Context`] is `!Send + !Sync`: QMCkl
//! contexts are not thread-safe, and the engine uses one context per
//! thread, sharing only plain buffers between threads (PLAN R-04).

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod adjugate;
mod context;
mod distance;
mod error;
mod layout;
mod mo;
mod sys;
mod system;

pub use context::Context;
pub use distance::{EeDistance, EnDistance};
pub use error::{Error, Result};
pub use layout::Layout;
pub use mo::MoVgl;
pub use system::NucleusCoord;

// The QMCkl exit codes an engine branches on, for use with
// [`Error::code`]. The full set is in `qmckl.h`; these are the ones this
// crate can return.
pub use sys::{
    QMCKL_FAILURE, QMCKL_INVALID_ARG_3, QMCKL_INVALID_CONTEXT, QMCKL_NOT_PROVIDED, QMCKL_SUCCESS,
};

#[cfg(test)]
mod tests;
