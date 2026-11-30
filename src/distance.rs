//! Electron–electron and electron–nucleus distances (PLAN §1.4,
//! spec §9).

use crate::context::Context;
use crate::error::{Error, Result};
use crate::sys;

impl Context {
    /// Electron–electron distances for all currently set walkers, in
    /// `[walk][electron][electron]` order: the C layout of Fortran's
    /// `distance(e, e, walk)` dummy, last index fastest.
    ///
    /// `out.len()` must be `walk_num * electron_num()^2`; checked
    /// **before** the FFI call, [`Error::Size`](crate::Error::Size)
    /// otherwise. Call [`Context::set_electron_coord`] first: with no
    /// walkers set the buffer is empty.
    pub fn ee_distance(&mut self, out: &mut [f64]) -> Result<()> {
        let w = self.electron_walk_num()?;
        let e = self.electron_num()?;
        let expected = w
            .checked_mul(e)
            .and_then(|x| x.checked_mul(e))
            .unwrap_or(usize::MAX);
        self.check_size("ee_distance", expected, out.len())?;
        self.check(sys::get_electron_ee_distance(self.handle(), out))
    }

    /// Electron–nucleus distances for all currently set walkers, in
    /// `[walk][electron][nucleus]` order: the C layout of Fortran's
    /// `distance(n, e, walk)` dummy, last index fastest.
    ///
    /// `out.len()` must be `walk_num * electron_num() * nucleus_num()`;
    /// checked **before** the FFI call,
    /// [`Error::Size`](crate::Error::Size) otherwise.
    pub fn en_distance(&mut self, out: &mut [f64]) -> Result<()> {
        let w = self.electron_walk_num()?;
        let e = self.electron_num()?;
        let n = self.nucleus_num()?;
        let expected = w
            .checked_mul(e)
            .and_then(|x| x.checked_mul(n))
            .unwrap_or(usize::MAX);
        self.check_size("en_distance", expected, out.len())?;
        self.check(sys::get_electron_en_distance(self.handle(), out))
    }
}

/// Zero-cost view over an `[walk][e][e]` electron–electron distance
/// buffer, the layout written by [`Context::ee_distance`].
#[derive(Debug, Clone, Copy)]
pub struct EeDistance<'a> {
    data: &'a [f64],
    walk_num: usize,
    electron_num: usize,
}

impl<'a> EeDistance<'a> {
    /// Wrap a buffer holding exactly `walk_num * electron_num^2`
    /// doubles.
    ///
    /// Returns [`Error::Size`](crate::Error::Size) when the length
    /// does not match.
    pub fn new(data: &'a [f64], walk_num: usize, electron_num: usize) -> Result<Self> {
        let expected = walk_num
            .checked_mul(electron_num)
            .and_then(|x| x.checked_mul(electron_num))
            .unwrap_or(usize::MAX);
        if data.len() != expected {
            return Err(Error::Size {
                what: "ee_distance",
                expected,
                actual: data.len(),
            });
        }
        Ok(Self {
            data,
            walk_num,
            electron_num,
        })
    }

    /// Number of walkers the buffer holds.
    pub fn walk_num(&self) -> usize {
        self.walk_num
    }

    /// Distance between electrons `i` and `j` of `walk`.
    ///
    /// Panics if any index is out of range: a caller bug.
    pub fn get(&self, walk: usize, i: usize, j: usize) -> f64 {
        let e = self.electron_num;
        assert!(
            walk < self.walk_num,
            "EeDistance::get: walk {walk} out of range (walk_num = {})",
            self.walk_num
        );
        assert!(
            i < e,
            "EeDistance::get: electron {i} out of range (electron_num = {e})"
        );
        assert!(
            j < e,
            "EeDistance::get: electron {j} out of range (electron_num = {e})"
        );
        // No overflow: with in-range indices (walk*e + i)*e + j is
        // < walk_num * e^2 = data.len() <= usize::MAX.
        self.data[(walk * e + i) * e + j]
    }
}

/// Zero-cost view over an `[walk][e][n]` electron–nucleus distance
/// buffer, the layout written by [`Context::en_distance`].
#[derive(Debug, Clone, Copy)]
pub struct EnDistance<'a> {
    data: &'a [f64],
    walk_num: usize,
    electron_num: usize,
    nucleus_num: usize,
}

impl<'a> EnDistance<'a> {
    /// Wrap a buffer holding exactly `walk_num * electron_num *
    /// nucleus_num` doubles.
    ///
    /// Returns [`Error::Size`](crate::Error::Size) when the length
    /// does not match.
    pub fn new(
        data: &'a [f64],
        walk_num: usize,
        electron_num: usize,
        nucleus_num: usize,
    ) -> Result<Self> {
        let expected = walk_num
            .checked_mul(electron_num)
            .and_then(|x| x.checked_mul(nucleus_num))
            .unwrap_or(usize::MAX);
        if data.len() != expected {
            return Err(Error::Size {
                what: "en_distance",
                expected,
                actual: data.len(),
            });
        }
        Ok(Self {
            data,
            walk_num,
            electron_num,
            nucleus_num,
        })
    }

    /// Number of walkers the buffer holds.
    pub fn walk_num(&self) -> usize {
        self.walk_num
    }

    /// Distance between electron `i` of `walk` and nucleus `k`.
    ///
    /// Panics if any index is out of range: a caller bug.
    pub fn get(&self, walk: usize, i: usize, k: usize) -> f64 {
        let e = self.electron_num;
        let n = self.nucleus_num;
        assert!(
            walk < self.walk_num,
            "EnDistance::get: walk {walk} out of range (walk_num = {})",
            self.walk_num
        );
        assert!(
            i < e,
            "EnDistance::get: electron {i} out of range (electron_num = {e})"
        );
        assert!(
            k < n,
            "EnDistance::get: nucleus {k} out of range (nucleus_num = {n})"
        );
        // No overflow: with in-range indices (walk*e + i)*n + k is
        // < walk_num * e * n = data.len() <= usize::MAX.
        self.data[(walk * e + i) * n + k]
    }
}
