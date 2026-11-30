//! Electrons and nuclei: counts, charges, coordinates, repulsion and
//! nuclear distances (PLAN §1.3, spec §7).

use crate::context::Context;
use crate::error::{count, Error, Result};
use crate::layout::Layout;
use crate::sys;

impl Context {
    /// Number of electrons.
    ///
    /// Fails with [`Error::Qmckl`] (code `QMCKL_NOT_PROVIDED`, 106) on a
    /// context that has not loaded a system yet.
    pub fn electron_num(&self) -> Result<usize> {
        let mut n: i64 = 0;
        self.check(sys::get_electron_num(self.handle(), &mut n))?;
        Ok(count(n))
    }

    /// Number of spin-up electrons.
    ///
    /// Fails with [`Error::Qmckl`] (code 106) on an empty context.
    pub fn electron_up_num(&self) -> Result<usize> {
        let mut n: i64 = 0;
        self.check(sys::get_electron_up_num(self.handle(), &mut n))?;
        Ok(count(n))
    }

    /// Number of spin-down electrons.
    ///
    /// Fails with [`Error::Qmckl`] (code 106) on an empty context.
    pub fn electron_down_num(&self) -> Result<usize> {
        let mut n: i64 = 0;
        self.check(sys::get_electron_down_num(self.handle(), &mut n))?;
        Ok(count(n))
    }

    /// Number of walkers whose coordinates are currently set (0 before
    /// the first `set_electron_coord`). Crate-internal: QMCkl reports it
    /// live, so the binding keeps no mirror of it (spec §0.3.4).
    pub(crate) fn electron_walk_num(&self) -> Result<usize> {
        let mut n: i64 = 0;
        self.check(sys::get_electron_walk_num(self.handle(), &mut n))?;
        Ok(count(n))
    }

    /// Number of nuclei.
    ///
    /// Fails with [`Error::Qmckl`] (code `QMCKL_NOT_PROVIDED`, 106) on a
    /// context that has not loaded a system yet.
    pub fn nucleus_num(&self) -> Result<usize> {
        let mut n: i64 = 0;
        self.check(sys::get_nucleus_num(self.handle(), &mut n))?;
        Ok(count(n))
    }

    /// Nuclear charges, one per nucleus.
    ///
    /// `out.len()` must equal `nucleus_num()`; checked **before** the
    /// FFI call, [`Error::Size`] otherwise (spec §7).
    pub fn nucleus_charge(&self, out: &mut [f64]) -> Result<()> {
        let n = self.nucleus_num()?;
        self.check_size("nucleus_charge", n, out.len())?;
        self.check(sys::get_nucleus_charge(self.handle(), out))
    }

    /// Nuclear coordinates as `[n][3]`, one `(x, y, z)` triplet per
    /// nucleus with [`Layout::Aos`] (QMCkl `transp = 'N'`), the same
    /// layout as the walkers; [`Layout::Soa`] gives `[3][n]` (`transp =
    /// 'T'`).
    ///
    /// `rustqmckl` owns the same two through its own `Layout`. `out.len()`
    /// must be `3 * nucleus_num()`; checked **before** the FFI call,
    /// [`Error::Size`] otherwise.
    pub fn nucleus_coord(&self, layout: Layout, out: &mut [f64]) -> Result<()> {
        let n = self.nucleus_num()?;
        let expected = n.checked_mul(3).ok_or(Error::Size {
            what: "nucleus_coord",
            expected: usize::MAX,
            actual: out.len(),
        })?;
        self.check_size("nucleus_coord", expected, out.len())?;
        self.check(sys::get_nucleus_coord(
            self.handle(),
            layout.as_c_char(),
            out,
        ))
    }

    /// Nucleus–nucleus Coulomb repulsion energy, in Hartree; recomputed
    /// through the provider on every call.
    pub fn nucleus_repulsion(&mut self) -> Result<f64> {
        let mut e = 0.0;
        self.check(sys::get_nucleus_repulsion(self.handle(), &mut e))?;
        Ok(e)
    }

    /// Pairwise nuclear distances as `[n][n]` (zero diagonal, symmetric).
    ///
    /// `out.len()` must be `nucleus_num()^2`; checked **before** the FFI
    /// call, [`Error::Size`] otherwise.
    pub fn nucleus_nn_distance(&mut self, out: &mut [f64]) -> Result<()> {
        let n = self.nucleus_num()?;
        let expected = n.checked_mul(n).ok_or(Error::Size {
            what: "nucleus_nn_distance",
            expected: usize::MAX,
            actual: out.len(),
        })?;
        self.check_size("nucleus_nn_distance", expected, out.len())?;
        self.check(sys::get_nucleus_nn_distance(self.handle(), out))
    }
}

/// Zero-cost view over a `[n][3]` nuclear-coordinate buffer, the layout
/// written by [`Context::nucleus_coord`].
#[derive(Debug, Clone, Copy)]
pub struct NucleusCoord<'a> {
    data: &'a [f64],
    nucleus_num: usize,
}

impl<'a> NucleusCoord<'a> {
    /// Wrap a buffer holding exactly `3 * nucleus_num` doubles.
    ///
    /// Returns [`Error::Size`] when the length does not match.
    pub fn new(data: &'a [f64], nucleus_num: usize) -> Result<Self> {
        let expected = nucleus_num.checked_mul(3).ok_or(Error::Size {
            what: "nucleus_coord",
            expected: usize::MAX,
            actual: data.len(),
        })?;
        if data.len() != expected {
            return Err(Error::Size {
                what: "nucleus_coord",
                expected,
                actual: data.len(),
            });
        }
        Ok(Self { data, nucleus_num })
    }

    /// Number of nuclei.
    pub fn nucleus_num(&self) -> usize {
        self.nucleus_num
    }

    /// The `(x, y, z)` coordinates of nucleus `i` (`data[3i..3i+3]`).
    ///
    /// Panics if `i >= nucleus_num()`: a caller bug.
    pub fn coord(&self, i: usize) -> [f64; 3] {
        let s = 3 * i;
        [self.data[s], self.data[s + 1], self.data[s + 2]]
    }
}
