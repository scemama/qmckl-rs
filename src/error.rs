//! Crate-wide error type.

use std::io;

/// Every error the binding can return.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A QMCkl call failed. `code` is the QMCkl exit code, `function` the
    /// C function that recorded the error in the context, `message` its
    /// text (falling back to `qmckl_string_of_error` when the record is
    /// empty).
    #[error("QMCkl error {code} in {function}: {message}")]
    Qmckl {
        /// QMCkl exit code (the `QMCKL_*` defines in `qmckl.h`).
        code: i32,
        /// Name of the QMCkl function that recorded the error.
        function: String,
        /// Recorded message, or `qmckl_string_of_error(code)`.
        message: String,
    },
    /// `qmckl_context_create` returned the null handle (allocation
    /// failure).
    #[error("QMCkl returned a null context")]
    NullContext,
    /// A caller-supplied buffer has the wrong length.
    #[error("{what}: expected {expected} elements, got {actual}")]
    Size {
        /// Which buffer was checked (e.g. `"nucleus_charge"`).
        what: &'static str,
        /// Number of elements QMCkl expects.
        expected: usize,
        /// Length of the buffer the caller passed.
        actual: usize,
    },
    /// QMCkl was built without TREXIO support, so `from_trexio` cannot
    /// work (PLAN R-06).
    #[error("QMCkl was built without TREXIO support")]
    NoTrexio,
    /// I/O error (currently: a TREXIO path that is not valid UTF-8 or
    /// contains a NUL byte).
    #[error("{0}")]
    Io(#[from] io::Error),
}

/// Crate-wide result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Convert a QMCkl count (`int64_t`) to a `usize`.
///
/// QMCkl never returns a negative count; the `debug_assert` catches a
/// real defect in tests (spec §5). A negative value would wrap in
/// release builds, but that is unreachable by contract.
pub(crate) fn count(v: i64) -> usize {
    debug_assert!(v >= 0, "QMCkl returned a negative count: {v}");
    v as usize
}
