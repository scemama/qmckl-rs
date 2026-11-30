//! The QMCkl context: creation, destruction, threads, error checking.

use std::ffi::CStr;
#[cfg(feature = "trexio")]
use std::ffi::CString;
use std::fmt;
#[cfg(feature = "trexio")]
use std::io::{Error as IoError, ErrorKind};
use std::marker::PhantomData;
#[cfg(feature = "trexio")]
use std::path::Path;

use crate::error::{Error, Result};
use crate::sys;

/// A QMCkl computation context: the safe wrapper around one
/// `qmckl_context` handle.
///
/// A context owns the system loaded through TREXIO
/// ([`Context::from_trexio`]): nuclei, the AO basis and the MO
/// coefficients. Determinants, ECP data and Jastrow parameters are the
/// caller's job (PLAN R-05).
///
/// QMCkl contexts are not thread-safe: `Context` is `!Send + !Sync`, and
/// the engine uses one context per thread, sharing only plain buffers
/// (PLAN R-04).
///
/// A fresh [`Context::new`] is *empty*: the system getters fail with
/// [`Error::Qmckl`] (code `QMCKL_NOT_PROVIDED`, 106) until a system has
/// been loaded.
pub struct Context {
    handle: sys::qmckl_context,
    _not_send_sync: PhantomData<*mut ()>,
}

impl Context {
    /// Create a fresh, empty QMCkl context.
    ///
    /// Returns [`Error::NullContext`] when `qmckl_context_create` fails
    /// to allocate (returns the null handle).
    pub fn new() -> Result<Self> {
        let handle = sys::context_create();
        if handle == sys::QMCKL_NULL_CONTEXT {
            return Err(Error::NullContext);
        }
        Ok(Self {
            handle,
            _not_send_sync: PhantomData,
        })
    }

    /// Load a TREXIO file (text or HDF5) into a fresh context: nuclei,
    /// AO basis and MO coefficients (PLAN R-05).
    ///
    /// This is `new()` + `qmckl_trexio_read(ctx, path, 4095)` (4095 is
    /// the largest `size_max` QMCkl accepts; see `sys::trexio_read`).
    ///
    /// Errors: [`Error::NoTrexio`] when QMCkl was built without TREXIO
    /// support; [`Error::Io`] when `path` is not valid UTF-8 or contains
    /// a NUL byte; [`Error::Qmckl`] on any other failure (unreadable
    /// file, unsupported format, ...).
    #[cfg(feature = "trexio")]
    pub fn from_trexio(path: impl AsRef<Path>) -> Result<Self> {
        let ctx = Self::new()?;
        let s = path
            .as_ref()
            .to_str()
            .ok_or_else(|| IoError::new(ErrorKind::InvalidInput, "path is not valid UTF-8"))?;
        let cstr = CString::new(s)
            .map_err(|_| IoError::new(ErrorKind::InvalidInput, "path contains a NUL byte"))?;
        match ctx.check(sys::trexio_read(ctx.handle, &cstr)) {
            Ok(()) => Ok(ctx),
            // QMCkl's text is "QMCkl was compiled without TREXIO" (or
            // similar): one case-sensitive check, no code inspection
            // (spec §5).
            Err(Error::Qmckl { message, .. }) if message.contains("TREXIO") => Err(Error::NoTrexio),
            Err(e) => Err(e),
        }
    }

    /// Version of the QMCkl library the crate was built against, from
    /// `qmckl.pc` at build time (PLAN R-08).
    pub fn version() -> &'static str {
        env!("QMCKL_DEP_VERSION")
    }

    /// Raw QMCkl handle, for the crate's own tests (spec §11).
    pub(crate) fn handle(&self) -> sys::qmckl_context {
        self.handle
    }

    /// Check a QMCkl exit code; on failure, read the context's stored
    /// error record and return [`Error::Qmckl`].
    ///
    /// Never calls `qmckl_check`, which returns the context's stored code
    /// rather than its argument (PLAN §1.1).
    pub(crate) fn check(&self, rc: sys::qmckl_exit_code) -> Result<()> {
        if rc == sys::QMCKL_SUCCESS {
            return Ok(());
        }
        let mut code = rc;
        let mut function = [0u8; sys::QMCKL_MAX_FUN_LEN];
        let mut message = [0u8; sys::QMCKL_MAX_MSG_LEN];
        let rc2 = sys::get_error(self.handle, &mut code, &mut function, &mut message);
        let function = text(&function);
        let mut message = text(&message);
        if rc2 != sys::QMCKL_SUCCESS || message.is_empty() {
            message = sys::string_of_error(rc);
        }
        let function = if function.is_empty() {
            "qmckl".to_string()
        } else {
            function
        };
        Err(Error::Qmckl {
            code,
            function,
            message,
        })
    }

    /// Check a caller-supplied buffer length before any FFI call (spec
    /// §7).
    pub(crate) fn check_size(
        &self,
        what: &'static str,
        expected: usize,
        actual: usize,
    ) -> Result<()> {
        if expected != actual {
            Err(Error::Size {
                what,
                expected,
                actual,
            })
        } else {
            Ok(())
        }
    }

    /// Set the number of OpenMP threads QMCkl uses in its kernels.
    ///
    /// `n` must be >= 1 and <= `i32::MAX`; values above `i32::MAX` are
    /// rejected with [`Error::Size`] before the call. QMCkl 1.2
    /// additionally rejects `n == 0` with `QMCKL_INVALID_ARG_2` (see the
    /// unit test `set_threads_round_trip`). Call this before the first
    /// MO evaluation.
    pub fn set_threads(&mut self, n: usize) -> Result<()> {
        let n = i32::try_from(n).map_err(|_| Error::Size {
            what: "num_threads",
            expected: i32::MAX as usize,
            actual: n,
        })?;
        self.check(sys::context_set_num_threads(self.handle, n))
    }

    /// Number of OpenMP threads, as set by [`Context::set_threads`]
    /// (a fresh context holds the QMCkl default,
    /// `omp_get_max_threads()` in an OpenMP build).
    pub fn threads(&self) -> Result<usize> {
        let mut n: i32 = 0;
        self.check(sys::context_get_num_threads(self.handle, &mut n))?;
        if n < 0 {
            // An impossible value: the context is corrupt (spec §6).
            return Err(Error::Size {
                what: "num_threads",
                expected: 0,
                actual: 0,
            });
        }
        Ok(n as usize)
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        let rc = sys::context_destroy(self.handle);
        if rc != sys::QMCKL_SUCCESS {
            eprintln!("qmckl-rs: qmckl_context_destroy failed with code {rc}");
        }
        self.handle = sys::QMCKL_NULL_CONTEXT;
    }
}

impl fmt::Debug for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never print the raw handle: it is an address.
        f.debug_struct("Context")
            .field("version", &Context::version())
            .finish()
    }
}

/// Decode a QMCkl error-string buffer: the bytes up to the first NUL,
/// converted lossily; the empty string when the buffer is empty or not
/// NUL-terminated.
fn text(buf: &[u8]) -> String {
    CStr::from_bytes_until_nul(buf)
        .ok()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}
