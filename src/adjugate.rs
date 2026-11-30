//! The adjugate of the Slater matrix (PLAN §1.5, spec §10).

use crate::context::Context;
use crate::error::{Error, Result};
use crate::sys;

impl Context {
    /// `B = det(A) * A^{-1}` (the transpose of the classical cofactor
    /// matrix) for the `n x n` column-major matrix `A`, with the
    /// determinant returned.
    ///
    /// Column-major storage, leading dimensions `lda` (for `a`) and
    /// `ldb` (for `b`); the engine stores the Slater matrix
    /// column-major, so no transpose is needed at the call site.
    /// `det == 0` means the matrix is singular: the adjugate is then
    /// unusable and the caller must reject the move (PLAN §1.5).
    ///
    /// Checked **before** the FFI call, [`Error::Size`] otherwise —
    /// QMCkl performs **no** argument check at all for `n <= 5`, so
    /// these checks are the only guard (spec §10), in this order:
    /// `n > 0` (`what = "adjugate:n"`), `lda >= n` / `ldb >= n`
    /// (`"adjugate:a"` / `"adjugate:b"`), `a.len() >= lda * n` /
    /// `b.len() >= ldb * n`.
    pub fn adjugate(
        &self,
        n: usize,
        a: &[f64],
        lda: usize,
        b: &mut [f64],
        ldb: usize,
    ) -> Result<f64> {
        if n == 0 {
            return Err(Error::Size {
                what: "adjugate:n",
                expected: 1,
                actual: 0,
            });
        }
        if lda < n {
            return Err(Error::Size {
                what: "adjugate:a",
                expected: n,
                actual: lda,
            });
        }
        if ldb < n {
            return Err(Error::Size {
                what: "adjugate:b",
                expected: n,
                actual: ldb,
            });
        }
        let a_len = lda.saturating_mul(n);
        if a.len() < a_len {
            return Err(Error::Size {
                what: "adjugate:a",
                expected: a_len,
                actual: a.len(),
            });
        }
        let b_len = ldb.saturating_mul(n);
        if b.len() < b_len {
            return Err(Error::Size {
                what: "adjugate:b",
                expected: b_len,
                actual: b.len(),
            });
        }
        let n = i64::try_from(n).map_err(|_| Error::Size {
            what: "adjugate:n",
            expected: i64::MAX as usize,
            actual: n,
        })?;
        let lda = i64::try_from(lda).map_err(|_| Error::Size {
            what: "adjugate:a",
            expected: i64::MAX as usize,
            actual: lda,
        })?;
        let ldb = i64::try_from(ldb).map_err(|_| Error::Size {
            what: "adjugate:b",
            expected: i64::MAX as usize,
            actual: ldb,
        })?;
        let mut det = 0.0;
        self.check(sys::adjugate(self.handle(), n, a, lda, b, ldb, &mut det))?;
        Ok(det)
    }
}
