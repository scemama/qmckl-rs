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

impl Error {
    /// The QMCkl exit code a C caller would have seen — the discriminator
    /// an engine branches on (same role as `rustqmckl::Error::code`).
    ///
    /// The binding's own pre-FFI checks carry the code QMCkl would have
    /// returned for them: a wrong buffer length is
    /// [`QMCKL_INVALID_ARG_3`](crate::QMCKL_INVALID_ARG_3), a null
    /// context is [`QMCKL_INVALID_CONTEXT`](crate::QMCKL_INVALID_CONTEXT),
    /// and an I/O or missing-TREXIO failure is
    /// [`QMCKL_FAILURE`](crate::QMCKL_FAILURE).
    pub fn code(&self) -> i32 {
        match self {
            Error::Qmckl { code, .. } => *code,
            Error::NullContext => crate::QMCKL_INVALID_CONTEXT,
            Error::Size { .. } => crate::QMCKL_INVALID_ARG_3,
            Error::NoTrexio | Error::Io(_) => crate::QMCKL_FAILURE,
        }
    }

    /// The QMCkl entry point that failed (e.g.
    /// `"qmckl_get_nucleus_charge"`), or `"qmckl-rs"` when the failure is
    /// the binding's own check made before any FFI call. Same role as
    /// `rustqmckl::Error::op`.
    pub fn op(&self) -> &str {
        match self {
            Error::Qmckl { function, .. } => function,
            _ => "qmckl-rs",
        }
    }

    /// The human-readable detail: QMCkl's recorded message, or the
    /// binding's own description. `Display` prints the same text; this is
    /// the structured read (same role as `rustqmckl::Error::detail`).
    pub fn detail(&self) -> std::borrow::Cow<'_, str> {
        use std::borrow::Cow;
        match self {
            Error::Qmckl { message, .. } => Cow::Borrowed(message),
            Error::NullContext => Cow::Borrowed("QMCkl returned a null context"),
            Error::Size {
                what,
                expected,
                actual,
            } => Cow::Owned(format!(
                "{what}: expected {expected} elements, got {actual}"
            )),
            Error::NoTrexio => Cow::Borrowed("QMCkl was built without TREXIO support"),
            Error::Io(e) => Cow::Owned(e.to_string()),
        }
    }
}

/// Convert a QMCkl count (`int64_t`) to a `usize`.
///
/// QMCkl never returns a negative count; the `debug_assert` catches a
/// real defect in tests (spec §5). A negative value would wrap in
/// release builds, but that is unreachable by contract.
pub(crate) fn count(v: i64) -> usize {
    debug_assert!(v >= 0, "QMCkl returned a negative count: {v}");
    v as usize
}
