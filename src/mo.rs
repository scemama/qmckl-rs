//! Electrons and molecular orbitals: walker coordinates, the MO count,
//! and MO values with gradients and Laplacians (PLAN §1.4, spec §8).

use crate::context::Context;
use crate::error::{count, Error, Result};
use crate::layout::Layout;
use crate::sys;

impl Context {
    /// Set the coordinates of `walk_num` walkers: `3 * electron_num()`
    /// doubles per walker, in the given [`Layout`].
    ///
    /// [`Layout::Aos`] is `[walk][electron][3]` (QMCkl `transp = 'N'`),
    /// the layout of the walkers HDF5; [`Layout::Soa`] is
    /// `[walk][3][electron]` (`transp = 'T'`). `rustqmckl` takes the same
    /// choice through its own `Layout`.
    ///
    /// `coords.len()` must be `3 * walk_num * electron_num()`; checked
    /// **before** the FFI call, [`Error::Size`] otherwise. The first
    /// call fixes the walker count the distance and MO facades size
    /// their buffers from; later calls may change it (PLAN §1.4).
    pub fn set_electron_coord(
        &mut self,
        layout: Layout,
        walk_num: usize,
        coords: &[f64],
    ) -> Result<()> {
        let e = self.electron_num()?;
        let expected = walk_num
            .checked_mul(e)
            .and_then(|x| x.checked_mul(3))
            .unwrap_or(usize::MAX);
        self.check_size("electron_coord", expected, coords.len())?;
        let walk_num = i64::try_from(walk_num).map_err(|_| Error::Size {
            what: "electron_coord:walk_num",
            expected: i64::MAX as usize,
            actual: walk_num,
        })?;
        self.check(sys::set_electron_coord(
            self.handle(),
            layout.as_c_char(),
            walk_num,
            coords,
        ))
    }

    /// Number of molecular orbitals in the loaded system.
    pub fn mo_num(&self) -> Result<usize> {
        let mut n: i64 = 0;
        self.check(sys::get_mo_basis_mo_num(self.handle(), &mut n))?;
        Ok(count(n))
    }

    /// Number of points the next MO evaluation will hold:
    /// `walk_num * electron_num()`. QMCkl reports `walk_num` live, so
    /// there is no mirror field that could go stale (spec §0.3.4).
    pub(crate) fn point_num(&self) -> Result<usize> {
        let w = self.electron_walk_num()?;
        let e = self.electron_num()?;
        w.checked_mul(e).ok_or(Error::Size {
            what: "point_num",
            expected: usize::MAX,
            actual: 0,
        })
    }

    /// MO values, gradients and Laplacians at every point, in
    /// `[point][5][mo]` order with components `(value, dx, dy, dz,
    /// lapl)` per MO (PLAN §1.4).
    ///
    /// A point is one electron of one walker:
    /// `point = walker * electron_num() + electron`.
    ///
    /// `out.len()` must be `point_num * 5 * mo_num()`; checked
    /// **before** the FFI call, [`Error::Size`] otherwise. Call
    /// [`Context::set_electron_coord`] first: with no walkers set the
    /// evaluation is empty.
    pub fn mo_vgl(&mut self, out: &mut [f64]) -> Result<()> {
        let p = self.point_num()?;
        let m = self.mo_num()?;
        let expected = p
            .checked_mul(5)
            .and_then(|x| x.checked_mul(m))
            .unwrap_or(usize::MAX);
        self.check_size("mo_vgl", expected, out.len())?;
        self.check(sys::get_mo_basis_mo_vgl(self.handle(), out))
    }
}

/// Zero-cost view over an `[point][5][mo]` MO VGL buffer, the layout
/// written by [`Context::mo_vgl`]: components per MO are
/// `(value, dx, dy, dz, lapl)`.
#[derive(Debug, Clone, Copy)]
pub struct MoVgl<'a> {
    data: &'a [f64],
    point_num: usize,
    mo_num: usize,
}

impl<'a> MoVgl<'a> {
    /// Wrap a buffer holding exactly `5 * point_num * mo_num` doubles.
    ///
    /// Returns [`Error::Size`] when the length does not match.
    pub fn new(data: &'a [f64], point_num: usize, mo_num: usize) -> Result<Self> {
        let expected = point_num
            .checked_mul(5)
            .and_then(|x| x.checked_mul(mo_num))
            .unwrap_or(usize::MAX);
        if data.len() != expected {
            return Err(Error::Size {
                what: "mo_vgl",
                expected,
                actual: data.len(),
            });
        }
        Ok(Self {
            data,
            point_num,
            mo_num,
        })
    }

    /// Number of points (`walk_num * electron_num()`).
    pub fn point_num(&self) -> usize {
        self.point_num
    }

    /// Number of molecular orbitals.
    pub fn mo_num(&self) -> usize {
        self.mo_num
    }

    /// MO value at `point`, orbital `mo` (component 0 of the five).
    ///
    /// Panics if `point` or `mo` is out of range: a caller bug.
    pub fn value(&self, point: usize, mo: usize) -> f64 {
        self.data[self.slot(point, 0, mo)]
    }

    /// MO gradient at `point`, orbital `mo`, `axis` 0/1/2 = x/y/z
    /// (components 1–3 of the five).
    ///
    /// Panics if `point`, `mo` or `axis` is out of range: a caller bug.
    pub fn grad(&self, point: usize, mo: usize, axis: usize) -> f64 {
        assert!(axis < 3, "MoVgl::grad: axis {axis} out of range");
        self.data[self.slot(point, axis + 1, mo)]
    }

    /// MO Laplacian at `point`, orbital `mo` (component 4 of the five).
    ///
    /// Panics if `point` or `mo` is out of range: a caller bug.
    pub fn lapl(&self, point: usize, mo: usize) -> f64 {
        self.data[self.slot(point, 4, mo)]
    }

    /// Flat index of `data` for `point`, component (0–4) and `mo`.
    ///
    /// Panics on out-of-range `point`/`mo`: a caller bug (the engine
    /// indexes this view in hot loops, so a debug-only assertion would
    /// not be enough — spec §8). The arithmetic cannot overflow: with
    /// in-range indices the offset is < `5 * point_num * mo_num` =
    /// `data.len() <= usize::MAX`.
    fn slot(&self, point: usize, component: usize, mo: usize) -> usize {
        assert!(
            point < self.point_num,
            "MoVgl::slot: point {point} out of range (point_num = {})",
            self.point_num
        );
        assert!(
            mo < self.mo_num,
            "MoVgl::slot: mo {mo} out of range (mo_num = {})",
            self.mo_num
        );
        (point * 5 + component) * self.mo_num + mo
    }
}
